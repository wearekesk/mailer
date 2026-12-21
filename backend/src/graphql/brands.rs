//! Brands: type, queries and mutations (settings, logo, SES identity, team,
//! media library). Other domains attach their brand-scoped collections at
//! the end of `impl Brand`.

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject, Upload};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db, state};
use super::lists::List;
use super::scalars::Date;
use super::segments::Segment;
use super::templates::Template;
use crate::database::entities::{apps, login, media_assets};
use crate::services::{
    account, brands as svc, housekeeping, lists as lists_svc, media, segments as segments_svc,
    ses_events, templates as templates_svc,
};
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    Brand as BrandTag, MediaAsset as MediaTag, OpaqueId, User as UserTag,
};

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SmtpSecurity {
    None,
    Ssl,
    Tls,
}

impl From<svc::SmtpSecurity> for SmtpSecurity {
    fn from(s: svc::SmtpSecurity) -> Self {
        match s {
            svc::SmtpSecurity::None => Self::None,
            svc::SmtpSecurity::Ssl => Self::Ssl,
            svc::SmtpSecurity::Tls => Self::Tls,
        }
    }
}

impl From<SmtpSecurity> for svc::SmtpSecurity {
    fn from(s: SmtpSecurity) -> Self {
        match s {
            SmtpSecurity::None => Self::None,
            SmtpSecurity::Ssl => Self::Ssl,
            SmtpSecurity::Tls => Self::Tls,
        }
    }
}

/// How the brand's campaigns and autoresponders are sent.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SendMethod {
    Smtp,
    /// Amazon SES v2 API with the account's SES credentials.
    SesApi,
}

impl From<svc::SendMethod> for SendMethod {
    fn from(m: svc::SendMethod) -> Self {
        match m {
            svc::SendMethod::Smtp => Self::Smtp,
            svc::SendMethod::SesApi => Self::SesApi,
        }
    }
}

impl From<SendMethod> for svc::SendMethod {
    fn from(m: SendMethod) -> Self {
        match m {
            SendMethod::Smtp => Self::Smtp,
            SendMethod::SesApi => Self::SesApi,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SesSetupState {
    /// No Amazon SES credentials in account settings.
    MissingCredentials,
    NotConfigured,
    /// Waiting for SNS to confirm the webhook subscription.
    PendingConfirmation,
    /// Partially configured; run `setupSesEvents` again.
    Incomplete,
    Active,
    /// AWS returned an error (see `error`).
    Error,
}

/// SES event publishing setup of a brand.
#[derive(SimpleObject)]
pub struct SesSetupStatus {
    pub state: SesSetupState,
    pub configuration_set: Option<String>,
    pub topic_arn: Option<String>,
    /// Endpoint SNS posts events to (`{APP_URL}/webhooks/sns/events`).
    pub webhook_url: String,
    /// Published SES event types (BOUNCE, COMPLAINT, DELIVERY, REJECT,
    /// RENDERING_FAILURE).
    pub event_types: Vec<String>,
    pub subscription_confirmed: bool,
    pub error: Option<String>,
}

impl From<ses_events::SetupStatus> for SesSetupStatus {
    fn from(s: ses_events::SetupStatus) -> Self {
        use ses_events::SetupState as S;
        Self {
            state: match s.state {
                S::MissingCredentials => SesSetupState::MissingCredentials,
                S::NotConfigured => SesSetupState::NotConfigured,
                S::PendingConfirmation => SesSetupState::PendingConfirmation,
                S::Incomplete => SesSetupState::Incomplete,
                S::Active => SesSetupState::Active,
                S::Error => SesSetupState::Error,
            },
            configuration_set: s.configuration_set,
            topic_arn: s.topic_arn,
            webhook_url: s.webhook_url,
            event_types: s.event_types,
            subscription_confirmed: s.subscription_confirmed,
            error: s.error,
        }
    }
}

#[derive(SimpleObject)]
pub struct SmtpSettings {
    pub host: Option<String>,
    pub port: Option<i32>,
    pub security: SmtpSecurity,
    pub username: Option<String>,
    /// Never returned; true when a password is stored.
    pub password_set: bool,
}

#[derive(SimpleObject)]
pub struct BrandStats {
    pub list_count: i32,
    pub subscriber_count: i32,
    pub campaign_count: i32,
    /// Recipients delivered in the last 30 days.
    #[graphql(name = "sentLast30Days")]
    pub sent_last_30_days: i32,
}

#[derive(SimpleObject)]
pub struct BrandQuota {
    /// Null = unlimited.
    pub allocated: Option<i32>,
    pub used: i32,
    /// Day of month the quota resets.
    pub reset_day: Option<i32>,
    pub next_reset_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SesIdentityStatus {
    NotConfigured,
    Pending,
    Success,
    Failed,
    TemporaryFailure,
}

impl From<svc::SesIdentityStatus> for SesIdentityStatus {
    fn from(s: svc::SesIdentityStatus) -> Self {
        match s {
            svc::SesIdentityStatus::NotConfigured => Self::NotConfigured,
            svc::SesIdentityStatus::Pending => Self::Pending,
            svc::SesIdentityStatus::Success => Self::Success,
            svc::SesIdentityStatus::Failed => Self::Failed,
            svc::SesIdentityStatus::TemporaryFailure => Self::TemporaryFailure,
        }
    }
}

#[derive(SimpleObject)]
pub struct DailyStat {
    pub date: Date,
    pub sent: i32,
    pub opens: i32,
    pub clicks: i32,
    pub subscribed: i32,
    pub unsubscribed: i32,
}

impl From<lists_svc::DailyStat> for DailyStat {
    fn from(d: lists_svc::DailyStat) -> Self {
        Self {
            date: Date(d.date),
            sent: clamp(d.sent),
            opens: clamp(d.opens),
            clicks: clamp(d.clicks),
            subscribed: clamp(d.subscribed),
            unsubscribed: clamp(d.unsubscribed),
        }
    }
}

pub(crate) fn clamp(v: i64) -> i32 {
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

#[derive(SimpleObject)]
pub struct BrandDashboard {
    pub total_subscribers: i32,
    /// Net change in active subscribers over the window.
    pub subscriber_delta: i32,
    pub campaigns_sent: i32,
    pub recipients: i32,
    /// 0..1
    pub avg_open_rate: f64,
    /// 0..1
    pub avg_click_rate: f64,
    pub series: Vec<DailyStat>,
}

pub struct TeamMember(pub login::Model);

#[Object]
impl TeamMember {
    async fn id(&self) -> OpaqueId<UserTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> Option<&str> {
        self.0.name.as_deref()
    }

    async fn email(&self) -> &str {
        self.0.username.as_deref().unwrap_or_default()
    }

    async fn two_factor_enabled(&self) -> bool {
        crate::services::auth::two_factor_enabled(&self.0)
    }

    /// Null = every brand of the account.
    async fn brand_ids(&self) -> Option<Vec<OpaqueId<BrandTag>>> {
        super::permissions::brand_ids_out(&account::member_access(&self.0).0)
    }

    /// Null = every brand of the account (brands you can't see are omitted).
    async fn brands(&self, ctx: &Context<'_>) -> Result<Option<Vec<Brand>>> {
        super::permissions::visible_brands(ctx, &account::member_access(&self.0).0).await
    }

    async fn scopes(&self) -> Vec<super::permissions::Scope> {
        super::permissions::scopes_out(account::member_access(&self.0).1)
    }
}

#[derive(SimpleObject)]
pub struct SubscriberConflict {
    pub email: String,
    pub list_count: i32,
    pub list_names: Vec<String>,
}

pub struct MediaAsset(pub media_assets::Model);

#[Object]
impl MediaAsset {
    async fn id(&self) -> OpaqueId<MediaTag> {
        OpaqueId::new(self.0.id)
    }

    async fn url(&self) -> String {
        media::url_for(&self.0.stored_name)
    }

    async fn thumbnail_url(&self) -> Option<String> {
        Some(media::url_for(&self.0.stored_name))
    }

    async fn filename(&self) -> &str {
        &self.0.filename
    }

    async fn mime_type(&self) -> Option<&str> {
        self.0.mime_type.as_deref()
    }

    async fn size(&self) -> Option<i32> {
        self.0.size
    }

    async fn width(&self) -> Option<i32> {
        self.0.width
    }

    async fn height(&self) -> Option<i32> {
        self.0.height
    }

    async fn alt(&self) -> Option<&str> {
        self.0.alt.as_deref()
    }

    async fn created_at(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp(self.0.created_at, 0).unwrap_or_default()
    }
}

// ── Brand ────────────────────────────────────────────────────────────────────

pub struct Brand(pub apps::Model);

fn on(v: Option<i16>) -> bool {
    v.unwrap_or(0) == 1
}

#[Object]
impl Brand {
    async fn id(&self) -> OpaqueId<BrandTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.app_name.as_deref().unwrap_or_default()
    }

    async fn from_name(&self) -> Option<&str> {
        self.0.from_name.as_deref()
    }

    async fn from_email(&self) -> Option<&str> {
        self.0.from_email.as_deref()
    }

    async fn reply_to(&self) -> Option<&str> {
        self.0.reply_to.as_deref()
    }

    async fn logo_url(&self) -> Option<String> {
        svc::logo_url(&self.0)
    }

    /// Default UTM query string appended to links.
    async fn query_string(&self) -> Option<&str> {
        self.0.query_string.as_deref()
    }

    async fn track_opens(&self) -> bool {
        self.0.opens_tracking.unwrap_or(1) == 1
    }

    async fn track_clicks(&self) -> bool {
        self.0.links_tracking.unwrap_or(1) == 1
    }

    /// New lists default to double opt-in.
    async fn default_double_opt_in(&self) -> bool {
        on(self.0.opt_in)
    }

    async fn hide_lists_from_preferences(&self) -> bool {
        on(self.0.hide_lists)
    }

    async fn allowed_attachments(&self) -> Option<&str> {
        self.0.allowed_attachments.as_deref()
    }

    async fn test_email_prefix(&self) -> Option<&str> {
        self.0.test_email_prefix.as_deref()
    }

    async fn gdpr_only(&self) -> bool {
        on(self.0.gdpr_only)
    }

    async fn gdpr_only_autoresponders(&self) -> bool {
        on(self.0.gdpr_only_ar)
    }

    async fn gdpr_options(&self) -> bool {
        on(self.0.gdpr_options)
    }

    /// Signup captcha in effect (NONE unless both keys are set).
    async fn captcha_provider(&self) -> super::common::CaptchaProvider {
        crate::services::captcha::provider(&self.0).into()
    }

    /// The provider chosen in settings, even if keys are still missing.
    async fn captcha_provider_setting(&self) -> super::common::CaptchaProvider {
        self.0
            .captcha_provider
            .as_deref()
            .and_then(crate::services::captcha::Provider::parse)
            .map(Into::into)
            .unwrap_or(
                if self
                    .0
                    .captcha_site_key
                    .as_deref()
                    .is_some_and(|s| !s.is_empty())
                {
                    super::common::CaptchaProvider::Recaptcha
                } else {
                    super::common::CaptchaProvider::None
                },
            )
    }

    async fn captcha_site_key(&self) -> Option<&str> {
        self.0.captcha_site_key.as_deref().filter(|s| !s.is_empty())
    }

    /// Never returned; true when stored.
    async fn captcha_secret_set(&self) -> bool {
        self.0
            .captcha_secret_key
            .as_deref()
            .is_some_and(|s| !s.is_empty())
    }

    async fn custom_domain(&self) -> Option<&str> {
        self.0.custom_domain.as_deref()
    }

    async fn custom_domain_protocol(&self) -> Option<&str> {
        self.0.custom_domain_protocol.as_deref()
    }

    async fn custom_domain_enabled(&self) -> bool {
        on(self.0.custom_domain_enabled)
    }

    async fn smtp(&self) -> SmtpSettings {
        SmtpSettings {
            host: self.0.smtp_host.clone().filter(|s| !s.is_empty()),
            port: self
                .0
                .smtp_port
                .as_deref()
                .and_then(|p| p.trim().parse().ok()),
            security: svc::SmtpSecurity::from_db(self.0.smtp_ssl.as_deref()).into(),
            username: self.0.smtp_username.clone().filter(|s| !s.is_empty()),
            password_set: self
                .0
                .smtp_password
                .as_deref()
                .is_some_and(|s| !s.is_empty()),
        }
    }

    async fn send_method(&self) -> SendMethod {
        svc::SendMethod::of(&self.0).into()
    }

    /// SES configuration set used for event publishing (set by
    /// `setupSesEvents`).
    async fn ses_configuration_set(&self) -> Option<&str> {
        self.0.ses_configuration_set.as_deref()
    }

    /// Live status of the SES event publishing setup (calls AWS).
    async fn ses_setup_status(&self, ctx: &Context<'_>) -> Result<SesSetupStatus> {
        Ok(
            ses_events::status(db(ctx), actor(ctx)?, &state(ctx).config.app_url, self.0.id)
                .await?
                .into(),
        )
    }

    async fn quota(&self) -> BrandQuota {
        let q = svc::quota(&self.0);
        BrandQuota {
            allocated: q.allocated,
            used: q.used,
            reset_day: q.reset_day,
            next_reset_at: q.next_reset_at,
        }
    }

    async fn stats(&self, ctx: &Context<'_>) -> Result<BrandStats> {
        let s = svc::stats(db(ctx), actor(ctx)?, &self.0).await?;
        Ok(BrandStats {
            list_count: clamp(s.list_count),
            subscriber_count: clamp(s.subscriber_count),
            campaign_count: clamp(s.campaign_count),
            sent_last_30_days: clamp(s.sent_last_30_days),
        })
    }

    async fn dashboard(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "Some(30)")] days: Option<i32>,
    ) -> Result<BrandDashboard> {
        let d = svc::dashboard(
            db(ctx),
            actor(ctx)?,
            &self.0,
            days.unwrap_or(30).clamp(1, 366) as i64,
        )
        .await?;
        Ok(BrandDashboard {
            total_subscribers: clamp(d.total_subscribers),
            subscriber_delta: clamp(d.subscriber_delta),
            campaigns_sent: clamp(d.campaigns_sent),
            recipients: clamp(d.recipients),
            avg_open_rate: d.avg_open_rate,
            avg_click_rate: d.avg_click_rate,
            series: d.series.into_iter().map(Into::into).collect(),
        })
    }

    async fn ses_identity_status(&self, ctx: &Context<'_>) -> Result<SesIdentityStatus> {
        Ok(svc::ses_identity_status(db(ctx), actor(ctx)?, &self.0)
            .await?
            .into())
    }

    #[allow(clippy::too_many_arguments)]
    async fn lists(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        #[graphql(default_with = "Some(true)")] include_hidden: Option<bool>,
        search: Option<String>,
    ) -> Result<Conn<List>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        let include_hidden = include_hidden.unwrap_or(true);
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(lists_svc::list_for_brand(
                    db,
                    actor,
                    brand_id,
                    include_hidden,
                    search.as_deref(),
                    page,
                )
                .await?
                .map(List))
            }
        })
        .await
    }

    async fn templates(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<Template>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(
                    templates_svc::list(db, actor, brand_id, search.as_deref(), page)
                        .await?
                        .map(Template),
                )
            }
        })
        .await
    }

    async fn segments(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<Segment>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(segments_svc::list_for_brand(db, actor, brand_id, page)
                .await?
                .map(Segment))
        })
        .await
    }

    async fn team(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<TeamMember>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(account::list_team(db, actor, brand_id, page)
                .await?
                .map(TeamMember))
        })
        .await
    }

    /// Emails subscribed to more than one list in this brand.
    async fn subscriber_conflicts(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<SubscriberConflict>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(housekeeping::conflicts(db, actor, brand_id, page)
                .await?
                .map(|c| SubscriberConflict {
                    email: c.email,
                    list_count: clamp(c.list_count),
                    list_names: c.list_names,
                }))
        })
        .await
    }

    async fn media(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<MediaAsset>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(media::list(db, actor, brand_id, search.as_deref(), page)
                    .await?
                    .map(MediaAsset))
            }
        })
        .await
    }

    // ── Fields contributed by other domains (campaigns, autoresponders,
    // ── rules, suppressions, blockedDomains, …) go below this line. ──────────

    // ── be-platform: rules & deliverability ─────────────────────────────────

    async fn rules(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<super::rules::Rule>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(crate::services::rules::list(db, actor, brand_id, page)
                .await?
                .map(super::rules::Rule))
        })
        .await
    }

    async fn suppressions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<super::deliverability::Suppression>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(crate::services::deliverability::list_suppressions(
                    db,
                    actor,
                    brand_id,
                    search.as_deref(),
                    page,
                )
                .await?
                .map(super::deliverability::Suppression))
            }
        })
        .await
    }

    async fn blocked_domains(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<super::deliverability::BlockedDomain>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(crate::services::deliverability::list_blocked_domains(
                    db,
                    actor,
                    brand_id,
                    search.as_deref(),
                    page,
                )
                .await?
                .map(super::deliverability::BlockedDomain))
            }
        })
        .await
    }
    // ── end be-platform ─────────────────────────────────────────────────────

    /// The brand's forms, by name (`forms:read`).
    async fn forms(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<super::forms::Form>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(crate::services::forms::list(db, actor, brand_id, page)
                .await?
                .map(super::forms::Form))
        })
        .await
    }

    // ── Sending domain (campaigns, autoresponders) ── owned by the sending
    // branch; keep this block at the end of `impl Brand`.

    #[allow(clippy::too_many_arguments)]
    async fn campaigns(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        status: Option<super::campaigns::CampaignStatusGql>,
        search: Option<String>,
    ) -> Result<Conn<super::campaigns::Campaign>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        let status = status.map(Into::into);
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(crate::services::campaigns::list(
                    db,
                    actor,
                    brand_id,
                    status,
                    search.as_deref(),
                    page,
                )
                .await?
                .map(super::campaigns::Campaign))
            }
        })
        .await
    }

    async fn autoresponders(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<super::autoresponders::Autoresponder>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let brand_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(
                crate::services::autoresponders::list_for_brand(db, actor, brand_id, page)
                    .await?
                    .map(super::autoresponders::Autoresponder),
            )
        })
        .await
    }
    // ── end sending domain ──

    /// Liquid tag presets for the editor (built-ins only; use
    /// `List.personalization` for a list's fields and segments).
    async fn personalization(
        &self,
        ctx: &Context<'_>,
    ) -> Result<super::personalization::Personalization> {
        super::personalization::for_brand(ctx, self.0.id).await
    }
}

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct SmtpInput {
    pub host: Option<String>,
    pub port: Option<i32>,
    pub security: Option<SmtpSecurity>,
    pub username: Option<String>,
    /// Omit to keep the stored password; empty string clears it.
    pub password: Option<String>,
}

#[derive(InputObject)]
pub struct BrandInput {
    pub name: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub query_string: Option<String>,
    pub track_opens: Option<bool>,
    pub track_clicks: Option<bool>,
    pub default_double_opt_in: Option<bool>,
    pub hide_lists_from_preferences: Option<bool>,
    pub allowed_attachments: Option<String>,
    pub test_email_prefix: Option<String>,
    pub gdpr_only: Option<bool>,
    pub gdpr_only_autoresponders: Option<bool>,
    pub gdpr_options: Option<bool>,
    /// Signup captcha provider; omit to keep the current one.
    pub captcha_provider: Option<super::common::CaptchaProvider>,
    /// Site key for the selected captcha provider.
    pub captcha_site_key: Option<String>,
    /// Secret key for the selected provider. Omit to keep; "" clears.
    pub captcha_secret_key: Option<String>,

    pub custom_domain: Option<String>,
    pub custom_domain_protocol: Option<String>,
    pub custom_domain_enabled: Option<bool>,
    pub smtp: Option<SmtpInput>,
    /// Omit to keep the stored method (SMTP for new brands). Changing it
    /// needs the account owner.
    pub send_method: Option<SendMethod>,
    /// Monthly quota. Omit to keep the stored value (unlimited for new
    /// brands); null or -1 = unlimited. Changing it needs the account owner.
    pub allocated_quota: async_graphql::MaybeUndefined<i32>,
}

impl From<BrandInput> for svc::BrandInput {
    fn from(i: BrandInput) -> Self {
        Self {
            name: i.name,
            from_name: i.from_name,
            from_email: i.from_email,
            reply_to: i.reply_to,
            query_string: i.query_string,
            track_opens: i.track_opens,
            track_clicks: i.track_clicks,
            default_double_opt_in: i.default_double_opt_in,
            hide_lists_from_preferences: i.hide_lists_from_preferences,
            allowed_attachments: i.allowed_attachments,
            test_email_prefix: i.test_email_prefix,
            gdpr_only: i.gdpr_only,
            gdpr_only_autoresponders: i.gdpr_only_autoresponders,
            gdpr_options: i.gdpr_options,
            captcha_provider: i.captcha_provider.map(Into::into),
            captcha_site_key: i.captcha_site_key,
            captcha_secret_key: i.captcha_secret_key,
            custom_domain: i.custom_domain,
            custom_domain_protocol: i.custom_domain_protocol,
            custom_domain_enabled: i.custom_domain_enabled,
            smtp: i.smtp.map(|s| svc::SmtpInput {
                host: s.host,
                port: s.port,
                security: s.security.map(Into::into),
                username: s.username,
                password: s.password,
            }),
            send_method: i.send_method.map(Into::into),
            allocated_quota: match i.allocated_quota {
                async_graphql::MaybeUndefined::Undefined => None,
                async_graphql::MaybeUndefined::Null => Some(None),
                async_graphql::MaybeUndefined::Value(q) => Some(Some(q)),
            },
        }
    }
}

#[derive(InputObject)]
pub struct TeamMemberInput {
    pub name: Option<String>,
    pub email: String,
    pub password: String,
    /// Null = every brand of the account (owners only).
    pub brand_ids: Option<Vec<OpaqueId<BrandTag>>>,
    /// Only scopes you hold yourself.
    pub scopes: Vec<super::permissions::Scope>,
}

#[derive(InputObject)]
pub struct UpdateTeamMemberInput {
    /// Omit to keep the name.
    pub name: Option<String>,
    /// Null = every brand of the account (owners only).
    pub brand_ids: Option<Vec<OpaqueId<BrandTag>>>,
    pub scopes: Vec<super::permissions::Scope>,
}

fn member_access(
    brand_ids: Option<Vec<OpaqueId<BrandTag>>>,
    scopes: Vec<super::permissions::Scope>,
) -> account::MemberAccess {
    account::MemberAccess {
        brand_ids: brand_ids.map(|v| v.into_iter().map(|b| b.raw()).collect()),
        scopes: super::permissions::scopes_in(scopes),
    }
}

// ── Query ────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct BrandsQuery;

#[Object]
impl BrandsQuery {
    async fn brands(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        search: Option<String>,
    ) -> Result<Conn<Brand>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(svc::list(db, actor, search.as_deref(), page)
                    .await?
                    .map(Brand))
            }
        })
        .await
    }

    async fn brand(&self, ctx: &Context<'_>, id: OpaqueId<BrandTag>) -> Result<Option<Brand>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(b) => Ok(Some(Brand(b))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

// ── Mutation ─────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct BrandsMutation;

#[Object]
impl BrandsMutation {
    async fn create_brand(&self, ctx: &Context<'_>, input: BrandInput) -> Result<Brand> {
        Ok(Brand(
            svc::create(db(ctx), actor(ctx)?, input.into()).await?,
        ))
    }

    async fn update_brand(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<BrandTag>,
        input: BrandInput,
    ) -> Result<Brand> {
        Ok(Brand(
            svc::update(db(ctx), actor(ctx)?, id.raw(), input.into()).await?,
        ))
    }

    async fn delete_brand(&self, ctx: &Context<'_>, id: OpaqueId<BrandTag>) -> Result<bool> {
        svc::delete(
            db(ctx),
            actor(ctx)?,
            &state(ctx).config.uploads_dir,
            id.raw(),
        )
        .await?;
        Ok(true)
    }

    async fn duplicate_brand(&self, ctx: &Context<'_>, id: OpaqueId<BrandTag>) -> Result<Brand> {
        Ok(Brand(svc::duplicate(db(ctx), actor(ctx)?, id.raw()).await?))
    }

    async fn upload_brand_logo(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<BrandTag>,
        file: Upload,
    ) -> Result<Brand> {
        let (_, bytes) = super::upload::read(ctx, &file, "file")?;
        Ok(Brand(
            svc::set_logo(
                db(ctx),
                actor(ctx)?,
                &state(ctx).config.uploads_dir,
                id.raw(),
                &bytes,
            )
            .await?,
        ))
    }

    async fn delete_brand_logo(&self, ctx: &Context<'_>, id: OpaqueId<BrandTag>) -> Result<Brand> {
        Ok(Brand(
            svc::delete_logo(
                db(ctx),
                actor(ctx)?,
                &state(ctx).config.uploads_dir,
                id.raw(),
            )
            .await?,
        ))
    }

    async fn verify_ses_identity(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
    ) -> Result<SesIdentityStatus> {
        Ok(
            svc::verify_ses_identity(db(ctx), actor(ctx)?, brand_id.raw())
                .await?
                .into(),
        )
    }

    /// Create or update the brand's SES configuration set
    /// (`mailer-<brand>`), SNS topic, HTTPS subscription to
    /// `/webhooks/sns/events` and event destination (BOUNCE, COMPLAINT,
    /// DELIVERY, REJECT, RENDERING_FAILURE).
    async fn setup_ses_events(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
    ) -> Result<SesSetupStatus> {
        Ok(ses_events::setup(
            db(ctx),
            actor(ctx)?,
            &state(ctx).config.app_url,
            brand_id.raw(),
        )
        .await?
        .into())
    }

    /// Add a team member with access to `brandIds` and `scopes`.
    async fn create_team_member(
        &self,
        ctx: &Context<'_>,
        input: TeamMemberInput,
    ) -> Result<TeamMember> {
        Ok(TeamMember(
            account::create_team_member(
                db(ctx),
                actor(ctx)?,
                account::TeamMemberInput {
                    name: input.name,
                    email: input.email,
                    password: input.password,
                    access: member_access(input.brand_ids, input.scopes),
                },
            )
            .await?,
        ))
    }

    /// Change a team member's name, brands and scopes.
    async fn update_team_member(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<UserTag>,
        input: UpdateTeamMemberInput,
    ) -> Result<TeamMember> {
        Ok(TeamMember(
            account::update_team_member(
                db(ctx),
                actor(ctx)?,
                id.raw(),
                input.name,
                member_access(input.brand_ids, input.scopes),
            )
            .await?,
        ))
    }

    async fn delete_team_member(&self, ctx: &Context<'_>, id: OpaqueId<UserTag>) -> Result<bool> {
        account::delete_team_member(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }

    async fn upload_media_asset(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        file: Upload,
        alt: Option<String>,
    ) -> Result<MediaAsset> {
        let (filename, bytes) = super::upload::read(ctx, &file, "file")?;
        Ok(MediaAsset(
            media::upload(
                db(ctx),
                actor(ctx)?,
                &state(ctx).config.uploads_dir,
                brand_id.raw(),
                &filename,
                &bytes,
                alt,
            )
            .await?,
        ))
    }

    async fn delete_media_assets(
        &self,
        ctx: &Context<'_>,
        ids: Vec<OpaqueId<MediaTag>>,
    ) -> Result<i32> {
        let ids: Vec<i32> = ids.iter().map(|i| i.raw()).collect();
        Ok(
            media::delete_many(db(ctx), actor(ctx)?, &state(ctx).config.uploads_dir, &ids).await?
                as i32,
        )
    }
}
