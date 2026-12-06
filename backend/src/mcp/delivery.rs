//! Delivery tools: campaign openers/clickers and SES event setup.

use rmcp::{
    ErrorData,
    handler::server::{
        tool::Extension,
        wrapper::{Json, Parameters},
    },
    schemars::JsonSchema,
    tool, tool_router,
};
use serde::{Deserialize, Serialize};

use super::MailerMcpServer;
use super::common::{actor, err};
use crate::services::pagination::PageRequest;
use crate::services::reports::{self as reports_svc, Activity, ActivityRow, ReportSource};
use crate::services::ses_events::{self, SetupState, SetupStatus};
use crate::utils::opaque_id::{Brand, Campaign, Link, OpaqueId, Subscriber};

#[derive(Debug, Serialize, JsonSchema)]
pub struct EngagedRecipient {
    pub subscriber_id: OpaqueId<Subscriber>,
    pub email: String,
    pub name: Option<String>,
    /// RFC 3339 time of the first open/click.
    pub first_at: Option<String>,
    /// RFC 3339 time of the latest open/click.
    pub last_at: Option<String>,
    /// Number of opens/clicks.
    pub count: i64,
}

fn rfc3339(t: i64) -> Option<String> {
    chrono::DateTime::from_timestamp(t, 0).map(|d| d.to_rfc3339())
}

impl From<ActivityRow> for EngagedRecipient {
    fn from(r: ActivityRow) -> Self {
        Self {
            subscriber_id: OpaqueId::new(r.subscriber_id),
            email: r.email,
            name: r.name,
            first_at: rfc3339(r.first_at),
            last_at: rfc3339(r.last_at),
            count: r.count,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct EngagedPage {
    pub recipients: Vec<EngagedRecipient>,
    pub total: u64,
    pub has_more: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct OpenersArgs {
    pub campaign_id: OpaqueId<Campaign>,
    /// Include bot and Apple Mail Privacy Protection opens (default false).
    #[serde(default)]
    pub include_machine: bool,
    /// Rows to skip (default 0).
    #[serde(default)]
    pub offset: u64,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ClickersArgs {
    pub campaign_id: OpaqueId<Campaign>,
    /// Only clicks on this link (ids from get_campaign_report top_links).
    pub link_id: Option<OpaqueId<Link>>,
    /// Include bot / link-scanner clicks (default false).
    #[serde(default)]
    pub include_machine: bool,
    /// Rows to skip (default 0).
    #[serde(default)]
    pub offset: u64,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SesBrandArg {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SesSetupOut {
    /// missing_credentials | not_configured | pending_confirmation |
    /// incomplete | active | error
    pub state: String,
    pub configuration_set: Option<String>,
    pub topic_arn: Option<String>,
    pub webhook_url: String,
    pub event_types: Vec<String>,
    pub subscription_confirmed: bool,
    pub error: Option<String>,
}

impl From<SetupStatus> for SesSetupOut {
    fn from(s: SetupStatus) -> Self {
        Self {
            state: match s.state {
                SetupState::MissingCredentials => "missing_credentials",
                SetupState::NotConfigured => "not_configured",
                SetupState::PendingConfirmation => "pending_confirmation",
                SetupState::Incomplete => "incomplete",
                SetupState::Active => "active",
                SetupState::Error => "error",
            }
            .into(),
            configuration_set: s.configuration_set,
            topic_arn: s.topic_arn,
            webhook_url: s.webhook_url,
            event_types: s.event_types,
            subscription_confirmed: s.subscription_confirmed,
            error: s.error,
        }
    }
}

impl MailerMcpServer {
    async fn engaged(
        &self,
        parts: &Extension<http::request::Parts>,
        campaign_id: i32,
        what: Activity,
        include_machine: bool,
        offset: u64,
        limit: Option<u64>,
    ) -> Result<Json<EngagedPage>, ErrorData> {
        let actor = actor(parts)?;
        let page = reports_svc::activity(
            &self.state.db,
            &actor,
            ReportSource::Campaign(campaign_id),
            what,
            include_machine,
            PageRequest::new(offset, limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(EngagedPage {
            total: page.total,
            has_more: page.has_next(),
            recipients: page.items.into_iter().map(Into::into).collect(),
        }))
    }
}

#[tool_router(router = delivery_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_campaign_openers",
        description = "Subscribers who opened a campaign, ordered by first open, with first/last open time and open count. Human opens only unless include_machine. Paginated with offset/limit.",
        title = "List campaign openers",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_campaign_openers(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<OpenersArgs>,
    ) -> Result<Json<EngagedPage>, ErrorData> {
        self.engaged(
            &parts,
            a.campaign_id.raw(),
            Activity::Opened,
            a.include_machine,
            a.offset,
            a.limit,
        )
        .await
    }

    #[tool(
        name = "list_campaign_clickers",
        description = "Subscribers who clicked a campaign link (optionally one link_id), ordered by first click, with first/last click time and click count. Human clicks only unless include_machine. Paginated with offset/limit.",
        title = "List campaign clickers",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_campaign_clickers(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ClickersArgs>,
    ) -> Result<Json<EngagedPage>, ErrorData> {
        self.engaged(
            &parts,
            a.campaign_id.raw(),
            Activity::Clicked(a.link_id.map(|l| l.raw())),
            a.include_machine,
            a.offset,
            a.limit,
        )
        .await
    }

    #[tool(
        name = "get_ses_setup_status",
        description = "Status of a brand's Amazon SES event publishing (configuration set, SNS topic, webhook subscription, event types). Reads from AWS with the account's SES credentials.",
        title = "Get SES setup status",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    pub async fn get_ses_setup_status(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SesBrandArg>,
    ) -> Result<Json<SesSetupOut>, ErrorData> {
        let actor = actor(&parts)?;
        let s = ses_events::status(
            &self.state.db,
            &actor,
            &self.state.config.app_url,
            a.brand_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(s.into()))
    }

    #[tool(
        name = "setup_ses_events",
        description = "Create or update the brand's Amazon SES configuration set (mailer-<brand>), SNS topic, HTTPS subscription to this install's /webhooks/sns/events and the event destination for BOUNCE, COMPLAINT, DELIVERY, REJECT and RENDERING_FAILURE. Changes the AWS account; safe to re-run.",
        title = "Set up SES events",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    pub async fn setup_ses_events(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SesBrandArg>,
    ) -> Result<Json<SesSetupOut>, ErrorData> {
        let actor = actor(&parts)?;
        let s = ses_events::setup(
            &self.state.db,
            &actor,
            &self.state.config.app_url,
            a.brand_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(s.into()))
    }
}
