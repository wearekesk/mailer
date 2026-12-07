//! SES event publishing setup for a brand: a SESv2 configuration set
//! `mailer-<brand token>` with an event destination publishing BOUNCE,
//! COMPLAINT, DELIVERY, REJECT and RENDERING_FAILURE to an SNS topic of the
//! same name, which is subscribed (HTTPS) to `{APP_URL}/webhooks/sns/events`.
//!
//! The AWS calls go through [`SesEventsApi`] so the orchestration
//! ([`ensure`], [`inspect`]) is unit-tested with a mock; [`AwsSesEventsApi`]
//! is the SDK implementation. Credentials are the brand owner's
//! (`login.s3_key` / `s3_secret` / `ses_endpoint`), as in `services::ses`.

use async_trait::async_trait;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter,
};

use crate::auth::{Actor, Scope};
use crate::database::entities::{apps, login};
use crate::services::authz;
use crate::services::ses::SesCredentials;
use crate::utils::errors::{AppError, AppResult};
use crate::utils::opaque_id::{Brand, OpaqueId};

/// Event destination name inside the configuration set.
pub const DESTINATION_NAME: &str = "mailer-events";
/// Published event types.
pub const EVENT_TYPES: [&str; 5] = [
    "BOUNCE",
    "COMPLAINT",
    "DELIVERY",
    "REJECT",
    "RENDERING_FAILURE",
];
/// Webhook path the SNS topic posts to.
pub const WEBHOOK_PATH: &str = "/webhooks/sns/events";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDestination {
    pub name: String,
    pub enabled: bool,
    pub topic_arn: Option<String>,
    pub event_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicSubscription {
    pub protocol: String,
    pub endpoint: String,
    /// `PendingConfirmation` until the webhook confirms it.
    pub subscription_arn: String,
}

impl TopicSubscription {
    pub fn is_pending(&self) -> bool {
        self.subscription_arn == "PendingConfirmation" || !self.subscription_arn.starts_with("arn:")
    }
}

/// The AWS operations used by setup/status.
#[async_trait]
pub trait SesEventsApi: Send + Sync {
    async fn configuration_set_exists(&self, name: &str) -> anyhow::Result<bool>;
    async fn create_configuration_set(&self, name: &str) -> anyhow::Result<()>;
    async fn event_destinations(&self, config_set: &str) -> anyhow::Result<Vec<EventDestination>>;
    /// Create or replace (`update = true`) the SNS event destination.
    async fn put_event_destination(
        &self,
        config_set: &str,
        dest: &EventDestination,
        update: bool,
    ) -> anyhow::Result<()>;
    /// Idempotent: returns the existing topic's ARN.
    async fn create_topic(&self, name: &str) -> anyhow::Result<String>;
    async fn subscriptions(&self, topic_arn: &str) -> anyhow::Result<Vec<TopicSubscription>>;
    async fn subscribe(
        &self,
        topic_arn: &str,
        protocol: &str,
        endpoint: &str,
    ) -> anyhow::Result<()>;
}

// ── Status ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupState {
    /// No SES credentials on the owner account.
    MissingCredentials,
    /// Nothing set up yet (no configuration set stored or found).
    NotConfigured,
    /// Configuration set and destination exist, but the SNS subscription
    /// hasn't been confirmed by the webhook yet.
    PendingConfirmation,
    /// Partially configured (destination missing/disabled, wrong events,
    /// no subscription to this install).
    Incomplete,
    Active,
    /// AWS call failed (see `error`).
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupStatus {
    pub state: SetupState,
    pub configuration_set: Option<String>,
    pub topic_arn: Option<String>,
    pub webhook_url: String,
    pub event_types: Vec<String>,
    pub subscription_confirmed: bool,
    pub error: Option<String>,
}

impl SetupStatus {
    fn bare(state: SetupState, webhook_url: &str) -> Self {
        Self {
            state,
            configuration_set: None,
            topic_arn: None,
            webhook_url: webhook_url.to_string(),
            event_types: Vec::new(),
            subscription_confirmed: false,
            error: None,
        }
    }
}

/// `mailer-<brand token>` (letters, digits, `-`, `_`; ≤ 64 chars).
pub fn configuration_set_name(brand_id: i32) -> String {
    let token: String = OpaqueId::<Brand>::new(brand_id)
        .to_string()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut name = format!("mailer-{token}");
    name.truncate(64);
    name
}

pub fn webhook_url(app_url: &str) -> String {
    format!("{}{WEBHOOK_PATH}", app_url.trim_end_matches('/'))
}

fn wanted_types() -> Vec<String> {
    EVENT_TYPES.iter().map(|s| s.to_string()).collect()
}

fn covers_all(types: &[String]) -> bool {
    EVENT_TYPES.iter().all(|t| types.iter().any(|x| x == t))
}

/// Read-only status of the setup for `config_set`.
pub async fn inspect(api: &dyn SesEventsApi, config_set: &str, webhook: &str) -> SetupStatus {
    match inspect_inner(api, config_set, webhook).await {
        Ok(s) => s,
        Err(e) => SetupStatus {
            configuration_set: Some(config_set.to_string()),
            error: Some(e.to_string()),
            ..SetupStatus::bare(SetupState::Error, webhook)
        },
    }
}

async fn inspect_inner(
    api: &dyn SesEventsApi,
    config_set: &str,
    webhook: &str,
) -> anyhow::Result<SetupStatus> {
    if !api.configuration_set_exists(config_set).await? {
        return Ok(SetupStatus::bare(SetupState::NotConfigured, webhook));
    }
    let mut status = SetupStatus {
        configuration_set: Some(config_set.to_string()),
        ..SetupStatus::bare(SetupState::Incomplete, webhook)
    };
    let dest = api
        .event_destinations(config_set)
        .await?
        .into_iter()
        .find(|d| d.name == DESTINATION_NAME);
    let Some(dest) = dest else {
        return Ok(status);
    };
    status.topic_arn = dest.topic_arn.clone();
    status.event_types = dest.event_types.clone();
    let Some(topic) = dest.topic_arn.as_deref() else {
        return Ok(status);
    };
    let sub = api
        .subscriptions(topic)
        .await?
        .into_iter()
        .find(|s| s.endpoint == webhook);
    status.subscription_confirmed = sub.as_ref().is_some_and(|s| !s.is_pending());
    status.state = match sub {
        _ if !dest.enabled || !covers_all(&dest.event_types) => SetupState::Incomplete,
        None => SetupState::Incomplete,
        Some(s) if s.is_pending() => SetupState::PendingConfirmation,
        Some(_) => SetupState::Active,
    };
    Ok(status)
}

/// Create or update everything, then report the status.
pub async fn ensure(
    api: &dyn SesEventsApi,
    config_set: &str,
    webhook: &str,
) -> anyhow::Result<SetupStatus> {
    if !api.configuration_set_exists(config_set).await? {
        api.create_configuration_set(config_set).await?;
    }
    let topic_arn = api.create_topic(config_set).await?;
    let protocol = if webhook.starts_with("https://") {
        "https"
    } else {
        "http"
    };
    let subscribed = api
        .subscriptions(&topic_arn)
        .await?
        .iter()
        .any(|s| s.endpoint == webhook);
    if !subscribed {
        api.subscribe(&topic_arn, protocol, webhook).await?;
    }
    let existing = api
        .event_destinations(config_set)
        .await?
        .into_iter()
        .any(|d| d.name == DESTINATION_NAME);
    let dest = EventDestination {
        name: DESTINATION_NAME.into(),
        enabled: true,
        topic_arn: Some(topic_arn),
        event_types: wanted_types(),
    };
    api.put_event_destination(config_set, &dest, existing)
        .await?;
    inspect_inner(api, config_set, webhook).await
}

// ── SNS topic allowlist ─────────────────────────────────────────────────────

/// Environment variable with extra accepted SNS topic ARNs
/// (comma-separated), for manual or legacy bounce/complaint topics.
pub const SNS_TOPIC_ARNS_ENV: &str = "SNS_TOPIC_ARNS";

/// Parse an `SNS_TOPIC_ARNS` value (commas, whitespace or semicolons).
pub fn parse_topic_arns(raw: &str) -> Vec<String> {
    raw.split([',', ';', ' ', '\n', '\t'])
        .map(str::trim)
        .filter(|s| s.starts_with("arn:"))
        .map(str::to_string)
        .collect()
}

fn configured_topic_arns() -> &'static [String] {
    static ARNS: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        parse_topic_arns(&std::env::var(SNS_TOPIC_ARNS_ENV).unwrap_or_default())
    });
    &ARNS
}

/// Whether SNS messages from `topic_arn` may be acted on: a topic created by
/// a brand's SES event setup, or one listed in `SNS_TOPIC_ARNS`.
pub async fn is_known_topic<C: ConnectionTrait>(db: &C, topic_arn: &str) -> AppResult<bool> {
    is_known_topic_with(db, configured_topic_arns(), topic_arn).await
}

pub(crate) async fn is_known_topic_with<C: ConnectionTrait>(
    db: &C,
    extra: &[String],
    topic_arn: &str,
) -> AppResult<bool> {
    let arn = topic_arn.trim();
    if arn.is_empty() {
        return Ok(false);
    }
    if extra.iter().any(|a| a == arn) {
        return Ok(true);
    }
    Ok(apps::Entity::find()
        .filter(apps::Column::SesTopicArn.eq(arn))
        .count(db)
        .await?
        > 0)
}

/// Store the brand's topic ARN (when it changed).
async fn remember_topic<C: ConnectionTrait>(
    db: &C,
    brand: &apps::Model,
    topic_arn: &str,
) -> AppResult<()> {
    if brand.ses_topic_arn.as_deref() != Some(topic_arn) {
        let mut a: apps::ActiveModel = brand.clone().into();
        a.ses_topic_arn = Set(Some(topic_arn.to_string()));
        a.update(db).await?;
    }
    Ok(())
}

// ── Credentials & authorized entry points ───────────────────────────────────

/// SES credentials of the brand owner, if configured.
pub async fn credentials<C: ConnectionTrait>(
    db: &C,
    owner_id: Option<i32>,
) -> AppResult<Option<SesCredentials>> {
    let Some(owner) = owner_id else {
        return Ok(None);
    };
    let Some(user) = login::Entity::find_by_id(owner).one(db).await? else {
        return Ok(None);
    };
    Ok(SesCredentials::from_login(&user))
}

/// Status of the brand's event setup (read-only AWS calls).
pub async fn status<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    app_url: &str,
    brand_id: i32,
) -> AppResult<SetupStatus> {
    actor.require(Scope::BrandsRead)?;
    let brand = authz::brand(db, actor, brand_id).await?;
    let webhook = webhook_url(app_url);
    let Some(creds) = credentials(db, brand.user_id).await? else {
        return Ok(SetupStatus::bare(SetupState::MissingCredentials, &webhook));
    };
    let Some(cs) = brand
        .ses_configuration_set
        .clone()
        .filter(|c| !c.is_empty())
    else {
        return Ok(SetupStatus::bare(SetupState::NotConfigured, &webhook));
    };
    let status = inspect(&AwsSesEventsApi::new(&creds), &cs, &webhook).await;
    // Backfill the allowlisted topic for setups made before it was stored
    // (read from the owner's own AWS account, so it is trustworthy).
    if let Some(arn) = status.topic_arn.as_deref() {
        remember_topic(db, &brand, arn).await?;
    }
    Ok(status)
}

/// Create/update the configuration set, SNS topic, subscription and event
/// destination; store the configuration set on the brand.
pub async fn setup<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    app_url: &str,
    brand_id: i32,
) -> AppResult<SetupStatus> {
    actor.require(Scope::BrandsWrite)?;
    let brand = authz::brand(db, actor, brand_id).await?;
    let Some(creds) = credentials(db, brand.user_id).await? else {
        return Err(AppError::Conflict(
            "Add your Amazon SES credentials in account settings first".into(),
        ));
    };
    setup_with(db, &AwsSesEventsApi::new(&creds), app_url, brand).await
}

/// [`setup`] after authorization, with an injectable API.
pub(crate) async fn setup_with<C: ConnectionTrait>(
    db: &C,
    api: &dyn SesEventsApi,
    app_url: &str,
    brand: apps::Model,
) -> AppResult<SetupStatus> {
    let webhook = webhook_url(app_url);
    if !(webhook.starts_with("https://") || webhook.starts_with("http://")) {
        return Err(AppError::Conflict(
            "APP_URL must be a public http(s) URL for SNS to reach".into(),
        ));
    }
    let cs = configuration_set_name(brand.id);
    let failed = |e: anyhow::Error| AppError::BadRequest(format!("Amazon SES setup failed: {e}"));
    // Allowlist the topic before subscribing: SNS posts the subscription
    // confirmation right away, and unknown topics are never confirmed.
    let topic_arn = api.create_topic(&cs).await.map_err(failed)?;
    remember_topic(db, &brand, &topic_arn).await?;
    let status = ensure(api, &cs, &webhook).await.map_err(failed)?;
    if brand.ses_configuration_set.as_deref() != Some(cs.as_str())
        || brand.ses_topic_arn.as_deref() != Some(topic_arn.as_str())
    {
        let mut a: apps::ActiveModel = brand.into();
        a.ses_configuration_set = Set(Some(cs));
        a.ses_topic_arn = Set(Some(topic_arn));
        a.update(db).await?;
    }
    Ok(status)
}

// ── AWS SDK implementation ──────────────────────────────────────────────────

pub struct AwsSesEventsApi {
    ses: aws_sdk_sesv2::Client,
    sns: aws_sdk_sns::Client,
}

impl AwsSesEventsApi {
    pub fn new(creds: &SesCredentials) -> Self {
        Self {
            ses: creds.sesv2(),
            sns: creds.sns(),
        }
    }
}

fn ctx<E>(op: &str, e: E) -> anyhow::Error
where
    E: std::error::Error + aws_sdk_sesv2::error::ProvideErrorMetadata + Send + Sync + 'static,
{
    match e.code() {
        Some("SignatureDoesNotMatch") => anyhow::anyhow!(
            "{op}: AWS rejected the secret access key. Re-enter the access key ID and its \
             secret access key together in account settings (the secret must belong to that \
             key ID; an SES SMTP password will not work)"
        ),
        Some("InvalidClientTokenId" | "UnrecognizedClientException") => anyhow::anyhow!(
            "{op}: AWS does not recognise the access key ID; check it in account settings"
        ),
        Some(code @ ("AccessDenied" | "AccessDeniedException" | "AuthorizationError")) => {
            anyhow::anyhow!(
                "{op}: {code}: the IAM user needs SES and SNS permissions ({})",
                e.message().unwrap_or_default()
            )
        }
        _ => anyhow::anyhow!("{op}: {}", aws_sdk_sesv2::error::DisplayErrorContext(e)),
    }
}

#[async_trait]
impl SesEventsApi for AwsSesEventsApi {
    async fn configuration_set_exists(&self, name: &str) -> anyhow::Result<bool> {
        match self
            .ses
            .get_configuration_set()
            .configuration_set_name(name)
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(e)
                if e.as_service_error()
                    .is_some_and(|s| s.is_not_found_exception()) =>
            {
                Ok(false)
            }
            Err(e) => Err(ctx("GetConfigurationSet", e)),
        }
    }

    async fn create_configuration_set(&self, name: &str) -> anyhow::Result<()> {
        self.ses
            .create_configuration_set()
            .configuration_set_name(name)
            .send()
            .await
            .map_err(|e| ctx("CreateConfigurationSet", e))?;
        Ok(())
    }

    async fn event_destinations(&self, config_set: &str) -> anyhow::Result<Vec<EventDestination>> {
        let out = self
            .ses
            .get_configuration_set_event_destinations()
            .configuration_set_name(config_set)
            .send()
            .await
            .map_err(|e| ctx("GetConfigurationSetEventDestinations", e))?;
        Ok(out
            .event_destinations()
            .iter()
            .map(|d| EventDestination {
                name: d.name().to_string(),
                enabled: d.enabled(),
                topic_arn: d.sns_destination().map(|s| s.topic_arn().to_string()),
                event_types: d
                    .matching_event_types()
                    .iter()
                    .map(|t| t.as_str().to_string())
                    .collect(),
            })
            .collect())
    }

    async fn put_event_destination(
        &self,
        config_set: &str,
        dest: &EventDestination,
        update: bool,
    ) -> anyhow::Result<()> {
        use aws_sdk_sesv2::types::{EventDestinationDefinition, EventType, SnsDestination};
        let topic = dest.topic_arn.clone().unwrap_or_default();
        let def = EventDestinationDefinition::builder()
            .enabled(dest.enabled)
            .set_matching_event_types(Some(
                dest.event_types
                    .iter()
                    .map(|t| EventType::from(t.as_str()))
                    .collect(),
            ))
            .sns_destination(SnsDestination::builder().topic_arn(topic).build()?)
            .build();
        if update {
            self.ses
                .update_configuration_set_event_destination()
                .configuration_set_name(config_set)
                .event_destination_name(&dest.name)
                .event_destination(def)
                .send()
                .await
                .map_err(|e| ctx("UpdateConfigurationSetEventDestination", e))?;
        } else {
            self.ses
                .create_configuration_set_event_destination()
                .configuration_set_name(config_set)
                .event_destination_name(&dest.name)
                .event_destination(def)
                .send()
                .await
                .map_err(|e| ctx("CreateConfigurationSetEventDestination", e))?;
        }
        Ok(())
    }

    async fn create_topic(&self, name: &str) -> anyhow::Result<String> {
        let out = self
            .sns
            .create_topic()
            .name(name)
            .send()
            .await
            .map_err(|e| ctx("CreateTopic", e))?;
        out.topic_arn()
            .map(str::to_string)
            .ok_or_else(|| anyhow::anyhow!("CreateTopic returned no TopicArn"))
    }

    async fn subscriptions(&self, topic_arn: &str) -> anyhow::Result<Vec<TopicSubscription>> {
        let out = self
            .sns
            .list_subscriptions_by_topic()
            .topic_arn(topic_arn)
            .send()
            .await
            .map_err(|e| ctx("ListSubscriptionsByTopic", e))?;
        Ok(out
            .subscriptions()
            .iter()
            .map(|s| TopicSubscription {
                protocol: s.protocol().unwrap_or_default().to_string(),
                endpoint: s.endpoint().unwrap_or_default().to_string(),
                subscription_arn: s.subscription_arn().unwrap_or_default().to_string(),
            })
            .collect())
    }

    async fn subscribe(
        &self,
        topic_arn: &str,
        protocol: &str,
        endpoint: &str,
    ) -> anyhow::Result<()> {
        self.sns
            .subscribe()
            .topic_arn(topic_arn)
            .protocol(protocol)
            .endpoint(endpoint)
            .send()
            .await
            .map_err(|e| ctx("Subscribe", e))?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    /// In-memory AWS stand-in recording every call.
    #[derive(Default)]
    pub struct MockApi {
        pub config_sets: Mutex<Vec<String>>,
        pub destinations: Mutex<Vec<EventDestination>>,
        pub topics: Mutex<Vec<String>>,
        pub subs: Mutex<Vec<(String, TopicSubscription)>>,
        pub calls: Mutex<Vec<String>>,
        pub fail_on: Option<&'static str>,
    }

    impl MockApi {
        fn call(&self, name: &str) -> anyhow::Result<()> {
            self.calls.lock().unwrap().push(name.to_string());
            if self.fail_on == Some(name) {
                anyhow::bail!("AccessDenied: {name}");
            }
            Ok(())
        }

        pub fn confirm_all(&self) {
            for (_, s) in self.subs.lock().unwrap().iter_mut() {
                s.subscription_arn = "arn:aws:sns:us-east-1:1:topic:abc".into();
            }
        }
    }

    #[async_trait]
    impl SesEventsApi for MockApi {
        async fn configuration_set_exists(&self, name: &str) -> anyhow::Result<bool> {
            self.call("GetConfigurationSet")?;
            Ok(self.config_sets.lock().unwrap().iter().any(|c| c == name))
        }
        async fn create_configuration_set(&self, name: &str) -> anyhow::Result<()> {
            self.call("CreateConfigurationSet")?;
            self.config_sets.lock().unwrap().push(name.into());
            Ok(())
        }
        async fn event_destinations(&self, _: &str) -> anyhow::Result<Vec<EventDestination>> {
            self.call("GetConfigurationSetEventDestinations")?;
            Ok(self.destinations.lock().unwrap().clone())
        }
        async fn put_event_destination(
            &self,
            _: &str,
            dest: &EventDestination,
            update: bool,
        ) -> anyhow::Result<()> {
            self.call(if update {
                "UpdateConfigurationSetEventDestination"
            } else {
                "CreateConfigurationSetEventDestination"
            })?;
            let mut d = self.destinations.lock().unwrap();
            d.retain(|x| x.name != dest.name);
            d.push(dest.clone());
            Ok(())
        }
        async fn create_topic(&self, name: &str) -> anyhow::Result<String> {
            self.call("CreateTopic")?;
            let arn = format!("arn:aws:sns:us-east-1:1:{name}");
            let mut t = self.topics.lock().unwrap();
            if !t.contains(&arn) {
                t.push(arn.clone());
            }
            Ok(arn)
        }
        async fn subscriptions(&self, topic: &str) -> anyhow::Result<Vec<TopicSubscription>> {
            self.call("ListSubscriptionsByTopic")?;
            Ok(self
                .subs
                .lock()
                .unwrap()
                .iter()
                .filter(|(t, _)| t == topic)
                .map(|(_, s)| s.clone())
                .collect())
        }
        async fn subscribe(
            &self,
            topic: &str,
            protocol: &str,
            endpoint: &str,
        ) -> anyhow::Result<()> {
            self.call("Subscribe")?;
            self.subs.lock().unwrap().push((
                topic.into(),
                TopicSubscription {
                    protocol: protocol.into(),
                    endpoint: endpoint.into(),
                    subscription_arn: "PendingConfirmation".into(),
                },
            ));
            Ok(())
        }
    }

    const HOOK: &str = "https://mail.example.com/webhooks/sns/events";

    #[tokio::test]
    async fn setup_creates_everything_then_is_idempotent() {
        let api = MockApi::default();
        let s = ensure(&api, "mailer-x", HOOK).await.unwrap();
        assert_eq!(s.state, SetupState::PendingConfirmation);
        assert_eq!(s.configuration_set.as_deref(), Some("mailer-x"));
        assert_eq!(
            s.topic_arn.as_deref(),
            Some("arn:aws:sns:us-east-1:1:mailer-x")
        );
        assert_eq!(s.event_types, wanted_types());
        assert!(!s.subscription_confirmed);
        {
            let calls = api.calls.lock().unwrap();
            for c in [
                "CreateConfigurationSet",
                "CreateTopic",
                "Subscribe",
                "CreateConfigurationSetEventDestination",
            ] {
                assert!(calls.contains(&c.to_string()), "{c}");
            }
            let subs = api.subs.lock().unwrap();
            assert_eq!(subs[0].1.protocol, "https");
        }

        // SNS confirmed via the webhook → active.
        api.confirm_all();
        assert_eq!(
            inspect(&api, "mailer-x", HOOK).await.state,
            SetupState::Active
        );

        // Second run updates in place: no new set, subscription or destination.
        api.calls.lock().unwrap().clear();
        let s = ensure(&api, "mailer-x", HOOK).await.unwrap();
        assert_eq!(s.state, SetupState::Active);
        let calls = api.calls.lock().unwrap();
        assert!(!calls.contains(&"CreateConfigurationSet".to_string()));
        assert!(!calls.contains(&"Subscribe".to_string()));
        assert!(calls.contains(&"UpdateConfigurationSetEventDestination".to_string()));
        assert_eq!(api.subs.lock().unwrap().len(), 1);
        assert_eq!(api.destinations.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn status_states() {
        let api = MockApi::default();
        assert_eq!(
            inspect(&api, "mailer-y", HOOK).await.state,
            SetupState::NotConfigured
        );
        api.config_sets.lock().unwrap().push("mailer-y".into());
        assert_eq!(
            inspect(&api, "mailer-y", HOOK).await.state,
            SetupState::Incomplete
        );
        // Destination missing event types → incomplete even when subscribed.
        api.destinations.lock().unwrap().push(EventDestination {
            name: DESTINATION_NAME.into(),
            enabled: true,
            topic_arn: Some("arn:t".into()),
            event_types: vec!["BOUNCE".into()],
        });
        api.subs.lock().unwrap().push((
            "arn:t".into(),
            TopicSubscription {
                protocol: "https".into(),
                endpoint: HOOK.into(),
                subscription_arn: "arn:aws:sns:x".into(),
            },
        ));
        let s = inspect(&api, "mailer-y", HOOK).await;
        assert_eq!(s.state, SetupState::Incomplete);
        assert!(s.subscription_confirmed);
        // Subscribed to a different install → incomplete.
        let s = inspect(
            &api,
            "mailer-y",
            "https://other.example/webhooks/sns/events",
        )
        .await;
        assert_eq!(s.state, SetupState::Incomplete);
    }

    #[tokio::test]
    async fn aws_errors_surface() {
        let api = MockApi {
            fail_on: Some("GetConfigurationSet"),
            ..Default::default()
        };
        let s = inspect(&api, "mailer-z", HOOK).await;
        assert_eq!(s.state, SetupState::Error);
        assert!(s.error.unwrap().contains("AccessDenied"));
        let api = MockApi {
            fail_on: Some("Subscribe"),
            ..Default::default()
        };
        assert!(ensure(&api, "mailer-z", HOOK).await.is_err());
    }

    #[test]
    fn names() {
        crate::utils::crypto::init_secret("test-secret-key-for-unit-tests-32b");
        let n = configuration_set_name(5);
        assert!(n.starts_with("mailer-"));
        assert!(n.len() <= 64);
        assert!(
            n.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_eq!(n, configuration_set_name(5));
        assert_ne!(n, configuration_set_name(6));
        assert_eq!(
            webhook_url("https://x.example/"),
            HOOK.replace("mail.example.com", "x.example")
        );
    }

    #[test]
    fn topic_arn_env_parsing() {
        assert_eq!(
            parse_topic_arns(" arn:aws:sns:us-east-1:1:a, arn:aws:sns:eu-west-1:2:b;junk ,,"),
            vec!["arn:aws:sns:us-east-1:1:a", "arn:aws:sns:eu-west-1:2:b"]
        );
        assert!(parse_topic_arns("").is_empty());
    }

    /// Setup stores the topic ARN; only stored or configured topics are
    /// known. Needs `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_setup_allowlists_its_topic() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        crate::utils::crypto::init_secret("test-secret-key-for-unit-tests-32b");
        let brand = apps::ActiveModel {
            app_name: Set(Some("SNS".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let api = MockApi::default();
        let topic = format!(
            "arn:aws:sns:us-east-1:1:{}",
            configuration_set_name(brand.id)
        );
        assert!(!is_known_topic_with(&db, &[], &topic).await.unwrap());
        setup_with(&db, &api, "https://mail.example.com", brand.clone())
            .await
            .unwrap();
        let stored = apps::Entity::find_by_id(brand.id)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.ses_topic_arn.as_deref(), Some(topic.as_str()));
        assert!(is_known_topic_with(&db, &[], &topic).await.unwrap());
        let other = "arn:aws:sns:us-east-1:999999999999:attacker";
        assert!(!is_known_topic_with(&db, &[], other).await.unwrap());
        assert!(!is_known_topic_with(&db, &[], "").await.unwrap());
        assert!(
            is_known_topic_with(&db, &[other.to_string()], other)
                .await
                .unwrap()
        );
        apps::Entity::delete_by_id(brand.id)
            .exec(&db)
            .await
            .unwrap();
    }
}
