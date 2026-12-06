//! Automation rules: when a trigger fires (subscribe, unsubscribe, campaign
//! sending/sent) run an action (notification email or JSON webhook).
//!
//! CRUD operations take the calling [`Actor`]; ownership is enforced through
//! [`authz`] and the sub-user area via `rules:*` scopes. The `dispatch*`
//! helpers are internal: they are called by the subscriber service and the
//! scheduler as the system and never exposed to API callers.

use std::collections::HashMap;

use schemars::JsonSchema;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    QueryFilter, QueryOrder,
};
use serde::{Deserialize, Serialize};

use crate::auth::{Actor, Scope};
use crate::database::entities::{apps, ares, campaigns, lists, rules, subscribers};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

/// Event a rule listens to (stored in `rules.trigger`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Subscribe,
    Unsubscribe,
    CampaignSending,
    CampaignSent,
}

impl Trigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Subscribe => "subscribe",
            Self::Unsubscribe => "unsubscribe",
            Self::CampaignSending => "campaign_sending",
            Self::CampaignSent => "campaign_sent",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "subscribe" => Self::Subscribe,
            "unsubscribe" => Self::Unsubscribe,
            "campaign_sending" => Self::CampaignSending,
            "campaign_sent" => Self::CampaignSent,
            _ => return None,
        })
    }
}

/// What a rule does (stored in `rules.action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Send a notification email to `notification_email`.
    Notify,
    /// POST a JSON body to `webhook_url`.
    Webhook,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notify => "notify",
            Self::Webhook => "webhook",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "notify" => Self::Notify,
            "webhook" => Self::Webhook,
            _ => return None,
        })
    }
}

/// Typed accessors over the stored row.
pub fn trigger_of(r: &rules::Model) -> Option<Trigger> {
    r.trigger_col.as_deref().and_then(Trigger::parse)
}

pub fn action_of(r: &rules::Model) -> Option<Action> {
    r.action.as_deref().and_then(Action::parse)
}

pub fn is_enabled(r: &rules::Model) -> bool {
    r.enabled.unwrap_or(0) == 1
}

/// Full rule definition (create and replace).
#[derive(Debug, Clone)]
pub struct RuleInput {
    pub trigger: Trigger,
    pub action: Action,
    pub notification_email: Option<String>,
    pub webhook_url: Option<String>,
    /// Optional list scope (must belong to the rule's brand).
    pub list_id: Option<i32>,
    /// Optional autoresponder scope (must belong to the rule's brand).
    pub autoresponder_id: Option<i32>,
}

/// Validated, normalized action target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub notification_email: Option<String>,
    pub webhook_url: Option<String>,
}

fn non_empty(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// Validate a webhook URL: absolute `http`/`https` with a host and no
/// embedded credentials.
pub fn validate_webhook_url(raw: &str) -> AppResult<String> {
    let bad = |m: &str| AppError::validation("webhookUrl", m);
    let url = url::Url::parse(raw.trim()).map_err(|_| bad("Webhook URL is not a valid URL"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(bad("Webhook URL must use http or https"));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(bad("Webhook URL must include a host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(bad("Webhook URL must not contain credentials"));
    }
    if raw.len() > 2048 {
        return Err(bad("Webhook URL is too long"));
    }
    Ok(url.to_string())
}

/// Check the fields the action needs and drop the ones it doesn't.
pub fn validate_target(
    action: Action,
    notification_email: Option<&str>,
    webhook_url: Option<&str>,
) -> AppResult<Target> {
    match action {
        Action::Notify => {
            let email = non_empty(notification_email).ok_or_else(|| {
                AppError::validation("notificationEmail", "Notification email is required")
            })?;
            if !crate::services::subscribers::is_valid_email(email) {
                return Err(AppError::validation(
                    "notificationEmail",
                    "Notification email is not a valid email address",
                ));
            }
            Ok(Target {
                notification_email: Some(email.to_lowercase()),
                webhook_url: None,
            })
        }
        Action::Webhook => {
            let url = non_empty(webhook_url)
                .ok_or_else(|| AppError::validation("webhookUrl", "Webhook URL is required"))?;
            Ok(Target {
                notification_email: None,
                webhook_url: Some(validate_webhook_url(url)?),
            })
        }
    }
}

/// Validate the input against `brand_id`: the target fields, and that the
/// referenced list / autoresponder belong to the brand (`NOT_FOUND`
/// otherwise).
async fn validate<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: &RuleInput,
) -> AppResult<Target> {
    let target = validate_target(
        input.action,
        input.notification_email.as_deref(),
        input.webhook_url.as_deref(),
    )?;
    if let Some(list_id) = input.list_id {
        authz::lists_in_brand(db, brand_id, &[list_id]).await?;
    }
    if let Some(ares_id) = input.autoresponder_id {
        let (a, l) = authz::autoresponder(db, actor, ares_id).await?;
        if l.app != Some(brand_id) {
            return Err(AppError::not_found(format!("autoresponder {ares_id}")));
        }
        if let Some(list_id) = input.list_id
            && a.list != Some(list_id)
        {
            return Err(AppError::validation(
                "autoresponderId",
                "The autoresponder does not belong to the selected list",
            ));
        }
    }
    Ok(target)
}

fn brand_of(r: &rules::Model) -> i32 {
    r.brand.or(r.app).unwrap_or_default()
}

pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<rules::Model>> {
    actor.require(Scope::RulesRead)?;
    authz::brand(db, actor, brand_id).await?;
    let select = rules::Entity::find()
        .filter(
            Condition::any().add(rules::Column::Brand.eq(brand_id)).add(
                Condition::all()
                    .add(rules::Column::Brand.is_null())
                    .add(rules::Column::App.eq(brand_id)),
            ),
        )
        .order_by_asc(rules::Column::Id);
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<rules::Model> {
    actor.require(Scope::RulesRead)?;
    authz::rule(db, actor, id).await
}

/// Create an (enabled) rule in `brand_id`.
pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    input: RuleInput,
) -> AppResult<rules::Model> {
    actor.require(Scope::RulesWrite)?;
    authz::brand(db, actor, brand_id).await?;
    let target = validate(db, actor, brand_id, &input).await?;
    Ok(rules::ActiveModel {
        brand: Set(Some(brand_id)),
        app: Set(Some(brand_id)),
        trigger_col: Set(Some(input.trigger.as_str().to_string())),
        action: Set(Some(input.action.as_str().to_string())),
        notification_email: Set(target.notification_email),
        endpoint: Set(target.webhook_url),
        list: Set(input.list_id),
        ares_id: Set(input.autoresponder_id),
        enabled: Set(Some(1)),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

/// Replace a rule's definition (its enabled state is kept).
pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: RuleInput,
) -> AppResult<rules::Model> {
    actor.require(Scope::RulesWrite)?;
    let row = authz::rule(db, actor, id).await?;
    let target = validate(db, actor, brand_of(&row), &input).await?;
    let mut active: rules::ActiveModel = row.into();
    active.trigger_col = Set(Some(input.trigger.as_str().to_string()));
    active.action = Set(Some(input.action.as_str().to_string()));
    active.notification_email = Set(target.notification_email);
    active.endpoint = Set(target.webhook_url);
    active.list = Set(input.list_id);
    active.ares_id = Set(input.autoresponder_id);
    Ok(active.update(db).await?)
}

pub async fn set_enabled<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    enabled: bool,
) -> AppResult<rules::Model> {
    actor.require(Scope::RulesWrite)?;
    let row = authz::rule(db, actor, id).await?;
    let mut active: rules::ActiveModel = row.into();
    active.enabled = Set(Some(i16::from(enabled)));
    Ok(active.update(db).await?)
}

/// Flip the enabled flag; returns the new state.
pub async fn toggle<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<bool> {
    actor.require(Scope::RulesWrite)?;
    let row = authz::rule(db, actor, id).await?;
    let enabled = !is_enabled(&row);
    set_enabled(db, actor, id, enabled).await?;
    Ok(enabled)
}

pub async fn delete<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::RulesWrite)?;
    authz::rule(db, actor, id).await?;
    rules::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

/// The rule's list scope, if set and still visible to `actor`.
pub async fn list_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    rule: &rules::Model,
) -> AppResult<Option<lists::Model>> {
    let Some(id) = rule.list else {
        return Ok(None);
    };
    match authz::list(db, actor, id).await {
        Ok(l) => Ok(Some(l)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The rule's autoresponder scope, if set and still visible to `actor`.
pub async fn autoresponder_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    rule: &rules::Model,
) -> AppResult<Option<ares::Model>> {
    let Some(id) = rule.ares_id else {
        return Ok(None);
    };
    match authz::autoresponder(db, actor, id).await {
        Ok((a, _)) => Ok(Some(a)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

// ── Event dispatch (internal) ───────────────────────────────────────────────

/// Fire every enabled rule of `brand_id` whose trigger matches. Rules scoped
/// to a list only fire when `list_id` matches. `context` is a flat
/// key/value bag rendered into notification emails and posted as JSON to
/// webhooks.
pub(crate) async fn dispatch<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    trigger: &str,
    list_id: Option<i32>,
    context: HashMap<String, String>,
) -> AppResult<()> {
    let mut list_scope = Condition::any().add(rules::Column::List.is_null());
    if let Some(id) = list_id {
        list_scope = list_scope.add(rules::Column::List.eq(id));
    }
    let matching = rules::Entity::find()
        .filter(rules::Column::Brand.eq(brand_id))
        .filter(rules::Column::TriggerCol.eq(trigger))
        .filter(rules::Column::Enabled.eq(1))
        .filter(list_scope)
        .all(db)
        .await?;

    for rule in matching {
        match action_of(&rule) {
            Some(Action::Notify) => fire_notify(db, brand_id, &rule, trigger, &context).await,
            Some(Action::Webhook) => fire_webhook(&rule, trigger, &context).await,
            None => tracing::debug!(action = ?rule.action, "rules::dispatch: unknown action"),
        }
    }
    Ok(())
}

async fn fire_notify<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    rule: &rules::Model,
    trigger: &str,
    context: &HashMap<String, String>,
) {
    let Some(to) = rule.notification_email.as_deref().filter(|s| !s.is_empty()) else {
        return;
    };

    let brand = apps::Entity::find_by_id(brand_id)
        .one(db)
        .await
        .ok()
        .flatten();
    let from_name = brand
        .as_ref()
        .and_then(|b| b.from_name.clone())
        .unwrap_or_else(|| "Mailer".to_string());
    let from_email = brand
        .as_ref()
        .and_then(|b| b.from_email.clone())
        .unwrap_or_else(|| "no-reply@mailer.local".to_string());
    let reply_to = brand
        .as_ref()
        .and_then(|b| b.reply_to.clone())
        .unwrap_or(from_email.clone());

    let mut keys: Vec<_> = context.keys().collect();
    keys.sort();
    let subject = format!("[{trigger}] notification");
    let mut body = format!("<h2>Mailer event: {trigger}</h2><ul>");
    let mut plain = format!("Mailer event: {trigger}\n");
    for k in keys {
        let v = &context[k];
        body.push_str(&format!(
            "<li><strong>{}:</strong> {}</li>",
            html_escape::encode_safe(k),
            html_escape::encode_safe(v)
        ));
        plain.push_str(&format!("{k}: {v}\n"));
    }
    body.push_str("</ul>");

    let outbound = crate::services::mailer::OutboundEmail {
        from_name,
        from_email,
        to_email: to.to_string(),
        to_name: None,
        reply_to,
        subject,
        html: body,
        plain,
        attachments: Vec::new(),
        ..Default::default()
    };

    let mailer: Box<dyn crate::services::mailer::EmailProvider> = brand
        .as_ref()
        .map(crate::services::mailer::mailer_for_brand)
        .unwrap_or_else(|| Box::new(crate::services::mailer::StubMailer));

    if let Err(e) = mailer.send(outbound).await {
        tracing::warn!(error = ?e, rule = rule.id, "rule notify send failed");
    }
}

async fn fire_webhook(rule: &rules::Model, trigger: &str, context: &HashMap<String, String>) {
    let Some(url) = rule.endpoint.as_deref().filter(|s| !s.is_empty()) else {
        return;
    };
    // Rows created before validation existed may hold anything.
    if validate_webhook_url(url).is_err() {
        tracing::warn!(rule = rule.id, "rule webhook URL invalid; skipped");
        return;
    }
    let mut body = serde_json::Map::new();
    body.insert(
        "trigger".into(),
        serde_json::Value::String(trigger.to_string()),
    );
    for (k, v) in context {
        body.insert(k.clone(), serde_json::Value::String(v.clone()));
    }
    // SSRF-guarded: private/loopback/link-local destinations are refused.
    if let Err(e) = crate::services::remote_fetch::post_json(
        url,
        &serde_json::Value::Object(body),
        std::time::Duration::from_secs(10),
    )
    .await
    {
        tracing::warn!(error = ?e, rule = rule.id, "rule webhook failed");
    }
}

/// Build a context for subscribe/unsubscribe events and dispatch.
pub(crate) async fn dispatch_subscriber_event<C: ConnectionTrait>(
    db: &C,
    trigger: &str,
    subscriber: &subscribers::Model,
) -> AppResult<()> {
    let list_id = subscriber.list.unwrap_or_default();
    let list = lists::Entity::find_by_id(list_id).one(db).await?;
    let brand_id = list.as_ref().and_then(|l| l.app).unwrap_or_default();
    if brand_id == 0 {
        return Ok(());
    }

    let mut ctx = HashMap::new();
    ctx.insert("name".into(), subscriber.name.clone().unwrap_or_default());
    ctx.insert("email".into(), subscriber.email.clone().unwrap_or_default());
    if let Some(l) = list {
        ctx.insert("list_name".into(), l.name.unwrap_or_default());
        ctx.insert(
            "list_id".into(),
            crate::utils::opaque_id::OpaqueId::<crate::utils::opaque_id::List>::new(l.id)
                .to_string(),
        );
    }
    dispatch(db, brand_id, trigger, Some(list_id), ctx).await
}

/// Build a context for campaign events and dispatch.
pub(crate) async fn dispatch_campaign<C: ConnectionTrait>(
    db: &C,
    brand_id: i32,
    campaign: &campaigns::Model,
    trigger: &str,
) -> AppResult<()> {
    use crate::utils::opaque_id::{Brand, Campaign, OpaqueId};
    let mut ctx = HashMap::new();
    ctx.insert(
        "campaign_title".into(),
        campaign.title.clone().unwrap_or_default(),
    );
    ctx.insert(
        "subject".into(),
        campaign.subject.clone().unwrap_or_default(),
    );
    ctx.insert(
        "from_name".into(),
        campaign.from_name.clone().unwrap_or_default(),
    );
    ctx.insert(
        "from_email".into(),
        campaign.from_email.clone().unwrap_or_default(),
    );
    ctx.insert(
        "brand_id".into(),
        OpaqueId::<Brand>::new(brand_id).to_string(),
    );
    ctx.insert(
        "campaign_id".into(),
        OpaqueId::<Campaign>::new(campaign.id).to_string(),
    );
    ctx.insert(
        "no_of_recipients".into(),
        campaign.recipients.unwrap_or(0).to_string(),
    );
    dispatch(db, brand_id, trigger, None, ctx).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_and_action_round_trip() {
        for t in [
            Trigger::Subscribe,
            Trigger::Unsubscribe,
            Trigger::CampaignSending,
            Trigger::CampaignSent,
        ] {
            assert_eq!(Trigger::parse(t.as_str()), Some(t));
        }
        for a in [Action::Notify, Action::Webhook] {
            assert_eq!(Action::parse(a.as_str()), Some(a));
        }
        assert!(Trigger::parse("bogus").is_none());
    }

    #[test]
    fn webhook_url_validation() {
        assert_eq!(
            validate_webhook_url(" https://hooks.example.com/x?y=1 ").unwrap(),
            "https://hooks.example.com/x?y=1"
        );
        assert!(validate_webhook_url("http://example.com").is_ok());
        for bad in [
            "ftp://example.com/x",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "not a url",
            "https://user:pw@example.com/",
            "/relative/path",
        ] {
            let err = validate_webhook_url(bad).unwrap_err();
            assert!(
                matches!(err, AppError::Validation { ref field, .. } if field == "webhookUrl"),
                "{bad}"
            );
        }
    }

    #[test]
    fn notify_requires_valid_email_and_drops_url() {
        let t = validate_target(
            Action::Notify,
            Some(" Ops@Example.com "),
            Some("https://ignored.example.com"),
        )
        .unwrap();
        assert_eq!(t.notification_email.as_deref(), Some("ops@example.com"));
        assert!(t.webhook_url.is_none());
        assert!(validate_target(Action::Notify, None, None).is_err());
        let err = validate_target(Action::Notify, Some("nope"), None).unwrap_err();
        assert!(
            matches!(err, AppError::Validation { ref field, .. } if field == "notificationEmail")
        );
    }

    #[test]
    fn webhook_requires_url_and_drops_email() {
        let t = validate_target(
            Action::Webhook,
            Some("ops@example.com"),
            Some("https://h.example.com/"),
        )
        .unwrap();
        assert!(t.notification_email.is_none());
        assert_eq!(t.webhook_url.as_deref(), Some("https://h.example.com/"));
        assert!(validate_target(Action::Webhook, None, Some("  ")).is_err());
    }
}
