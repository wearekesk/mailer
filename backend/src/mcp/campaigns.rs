//! Campaign tools.

use std::path::Path;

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
use super::common::{Ack, FormatArg, actor, err, new_content_format};
use crate::database::entities::campaigns;
use crate::services::campaigns::{self as svc, Audience, CampaignStatus};
use crate::services::pagination::PageRequest;
use crate::utils::opaque_id::{Brand, Campaign, List, OpaqueId, Segment, Template};

fn status_str(s: CampaignStatus) -> &'static str {
    match s {
        CampaignStatus::Draft => "draft",
        CampaignStatus::Scheduled => "scheduled",
        CampaignStatus::Sending => "sending",
        CampaignStatus::Sent => "sent",
        CampaignStatus::Stopped => "stopped",
    }
}

fn parse_status(s: &str) -> Result<CampaignStatus, ErrorData> {
    Ok(match s.trim().to_ascii_lowercase().as_str() {
        "draft" => CampaignStatus::Draft,
        "scheduled" => CampaignStatus::Scheduled,
        "sending" => CampaignStatus::Sending,
        "sent" => CampaignStatus::Sent,
        "stopped" => CampaignStatus::Stopped,
        _ => {
            return Err(ErrorData::invalid_params(
                "status must be one of draft, scheduled, sending, sent, stopped",
                None,
            ));
        }
    })
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CampaignSummary {
    pub id: OpaqueId<Campaign>,
    pub title: String,
    pub subject: String,
    /// draft | scheduled | sending | sent | stopped
    pub status: String,
    pub recipients: i32,
    pub to_send: i32,
    pub scheduled_at: Option<String>,
    pub sent_at: Option<String>,
}

impl From<&campaigns::Model> for CampaignSummary {
    fn from(c: &campaigns::Model) -> Self {
        Self {
            id: OpaqueId::new(c.id),
            title: c.title.clone().unwrap_or_default(),
            subject: c.subject.clone().unwrap_or_default(),
            status: status_str(svc::status_of(c)).into(),
            recipients: c.recipients.unwrap_or(0),
            to_send: c.to_send.unwrap_or(0),
            scheduled_at: svc::scheduled_at(c).map(|d| d.to_rfc3339()),
            sent_at: svc::sent_at(c).map(|d| d.to_rfc3339()),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AudienceOut {
    pub list_ids: Vec<OpaqueId<List>>,
    pub excluded_list_ids: Vec<OpaqueId<List>>,
    pub segment_ids: Vec<OpaqueId<Segment>>,
    pub excluded_segment_ids: Vec<OpaqueId<Segment>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CampaignOut {
    #[serde(flatten)]
    pub summary: CampaignSummary,
    pub brand_id: Option<OpaqueId<Brand>>,
    pub label: Option<String>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub html: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text).
    pub format: FormatArg,
    pub query_string: Option<String>,
    pub track_opens: bool,
    pub track_clicks: bool,
    pub timezone: Option<String>,
    pub audience: AudienceOut,
}

impl From<campaigns::Model> for CampaignOut {
    fn from(c: campaigns::Model) -> Self {
        let a = Audience::of(&c);
        Self {
            summary: CampaignSummary::from(&c),
            brand_id: c.app.map(OpaqueId::new),
            label: c.label,
            from_name: c.from_name,
            from_email: c.from_email,
            reply_to: c.reply_to,
            html: c.html_text,
            plain_text: c.plain_text,
            format: c.body_format.into(),
            query_string: c.query_string,
            track_opens: c.opens_tracking.unwrap_or(1) != 0,
            track_clicks: c.links_tracking.unwrap_or(1) != 0,
            timezone: c.timezone.filter(|t| !t.is_empty() && t != "0"),
            audience: AudienceOut {
                list_ids: a.lists.into_iter().map(OpaqueId::new).collect(),
                excluded_list_ids: a.excluded_lists.into_iter().map(OpaqueId::new).collect(),
                segment_ids: a.segments.into_iter().map(OpaqueId::new).collect(),
                excluded_segment_ids: a.excluded_segments.into_iter().map(OpaqueId::new).collect(),
            },
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CampaignPage {
    pub campaigns: Vec<CampaignSummary>,
    pub total: u64,
    pub has_more: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListCampaignsArgs {
    pub brand_id: OpaqueId<Brand>,
    /// Optional: draft | scheduled | sending | sent | stopped
    pub status: Option<String>,
    /// Optional text search in title/subject/label.
    pub search: Option<String>,
    /// Rows to skip (default 0).
    #[serde(default)]
    pub offset: u64,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CampaignArg {
    /// Opaque campaign id.
    pub campaign_id: OpaqueId<Campaign>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateCampaignArgs {
    pub brand_id: OpaqueId<Brand>,
    /// Internal name.
    pub title: String,
    pub subject: String,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: String,
    pub label: Option<String>,
    /// Start from a template's content.
    pub template_id: Option<OpaqueId<Template>>,
    /// HTML body (MJML is compiled at send time).
    pub html: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text). Without a body the
    /// template's format is kept; otherwise defaults to `plain` when only
    /// `plain_text` is given, else `both`.
    pub format: Option<FormatArg>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateCampaignArgs {
    pub campaign_id: OpaqueId<Campaign>,
    /// Omitted fields are left unchanged.
    pub title: Option<String>,
    pub subject: Option<String>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub label: Option<String>,
    pub query_string: Option<String>,
    pub track_opens: Option<bool>,
    pub track_clicks: Option<bool>,
    /// Replaces the HTML body (the editor JSON is cleared).
    pub html: Option<String>,
    pub plain_text: Option<String>,
    /// `plain` (text only; opens can't be tracked), `html` (HTML only) or
    /// `both` (HTML plus plain text).
    pub format: Option<FormatArg>,
}

#[derive(Debug, Deserialize, JsonSchema, Default)]
pub struct AudienceArgs {
    #[serde(default)]
    pub list_ids: Vec<OpaqueId<List>>,
    #[serde(default)]
    pub excluded_list_ids: Vec<OpaqueId<List>>,
    #[serde(default)]
    pub segment_ids: Vec<OpaqueId<Segment>>,
    #[serde(default)]
    pub excluded_segment_ids: Vec<OpaqueId<Segment>>,
}

impl From<AudienceArgs> for Audience {
    fn from(a: AudienceArgs) -> Self {
        Audience {
            lists: a.list_ids.iter().map(|i| i.raw()).collect(),
            excluded_lists: a.excluded_list_ids.iter().map(|i| i.raw()).collect(),
            segments: a.segment_ids.iter().map(|i| i.raw()).collect(),
            excluded_segments: a.excluded_segment_ids.iter().map(|i| i.raw()).collect(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ScheduleArgs {
    pub campaign_id: OpaqueId<Campaign>,
    /// RFC 3339 (`2026-12-24T09:00:00Z`) or local `YYYY-MM-DDTHH:MM` in
    /// `timezone`.
    pub send_at: String,
    /// IANA timezone, e.g. `Europe/Paris` (default UTC).
    pub timezone: Option<String>,
    /// Recipients; omit to use the campaign's saved audience.
    pub audience: Option<AudienceArgs>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SendArgs {
    pub campaign_id: OpaqueId<Campaign>,
    /// Recipients; omit to use the campaign's saved audience.
    pub audience: Option<AudienceArgs>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TestSendArgs {
    pub campaign_id: OpaqueId<Campaign>,
    /// Up to 5 email addresses.
    pub recipients: Vec<String>,
    /// Personalise with a sample subscriber of this list.
    pub list_id: Option<OpaqueId<List>>,
}

fn audience_or_saved(arg: Option<AudienceArgs>, c: &campaigns::Model) -> Audience {
    match arg {
        Some(a) => a.into(),
        None => Audience::of(c),
    }
}

#[tool_router(router = campaigns_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_campaigns",
        description = "List a brand's campaigns (newest first), paginated with offset/limit. Returns opaque ids usable with the other campaign tools.",
        title = "List campaigns",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_campaigns(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListCampaignsArgs>,
    ) -> Result<Json<CampaignPage>, ErrorData> {
        let actor = actor(&parts)?;
        let status = a.status.as_deref().map(parse_status).transpose()?;
        let page = svc::list(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            status,
            a.search.as_deref(),
            PageRequest::new(a.offset, a.limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(CampaignPage {
            has_more: page.has_next(),
            total: page.total,
            campaigns: page.items.iter().map(CampaignSummary::from).collect(),
        }))
    }

    #[tool(
        name = "get_campaign",
        description = "Get a campaign with its content, settings, audience and status.",
        title = "Get campaign",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CampaignArg>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let c = svc::get(&self.state.db, &actor, a.campaign_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(c.into()))
    }

    #[tool(
        name = "create_campaign",
        description = "Create a draft campaign in a brand, optionally from a template or with an HTML body. Personalize subject, HTML and plain text with Liquid: {{ subscriber.first_name | default: \"there\" }}, {{ subscriber.email }}, {{ subscriber.<field_slug> }}, {{ list.name }}, {{ brand.name }}, {{ campaign.subject }}, {{ links.unsubscribe }}, {{ links.webversion }}, {{ links.preferences }}, {{ today | date: \"%B %-d, %Y\" }}, and {% if subscriber.segments contains \"<segment_id>\" %}…{% endif %}; legacy [Name] / [unsubscribe] tags still work. Call get_personalization_tags for the exact tags of a brand or list. Liquid syntax errors are rejected.",
        title = "Create campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CreateCampaignArgs>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let mut c = svc::create(
            db,
            &actor,
            a.brand_id.raw(),
            svc::CreateCampaign {
                title: a.title,
                subject: a.subject,
                from_name: a.from_name,
                from_email: a.from_email,
                reply_to: a.reply_to,
                label: a.label,
                template_id: a.template_id.map(|t| t.raw()),
            },
        )
        .await
        .map_err(err)?;
        if a.html.is_some() || a.plain_text.is_some() || a.format.is_some() {
            let format = new_content_format(a.format, a.html.as_deref(), a.plain_text.as_deref());
            let template_json = if a.html.is_some() {
                None
            } else {
                c.template_json.clone()
            };
            // New HTML without text: regenerate rather than keep the
            // template's text part.
            let regenerate = a.html.is_some() && a.plain_text.is_none();
            c = svc::update_content(
                db,
                &actor,
                c.id,
                svc::EmailContent {
                    template_json,
                    html: a.html.or(c.html_text.clone()).unwrap_or_default(),
                    plain_text: if regenerate {
                        None
                    } else {
                        a.plain_text.or(c.plain_text.clone())
                    },
                    format,
                },
            )
            .await
            .map_err(err)?;
        }
        Ok(Json(c.into()))
    }

    #[tool(
        name = "update_campaign",
        description = "Update a draft or scheduled campaign; omitted fields are unchanged. Personalize subject, HTML and plain text with Liquid: {{ subscriber.first_name | default: \"there\" }}, {{ subscriber.email }}, {{ subscriber.<field_slug> }}, {{ list.name }}, {{ brand.name }}, {{ campaign.subject }}, {{ links.unsubscribe }}, {{ links.webversion }}, {{ links.preferences }}, {{ today | date: \"%B %-d, %Y\" }}, and {% if subscriber.segments contains \"<segment_id>\" %}…{% endif %}; legacy [Name] / [unsubscribe] tags still work. Call get_personalization_tags for the exact tags of a brand or list. Liquid syntax errors are rejected.",
        title = "Update campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateCampaignArgs>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let id = a.campaign_id.raw();
        let c = svc::get(db, &actor, id).await.map_err(err)?;
        let details_changed = a.title.is_some()
            || a.subject.is_some()
            || a.from_name.is_some()
            || a.from_email.is_some()
            || a.reply_to.is_some()
            || a.label.is_some()
            || a.query_string.is_some()
            || a.track_opens.is_some()
            || a.track_clicks.is_some();
        let mut c = if details_changed {
            svc::update(
                db,
                &actor,
                id,
                svc::CampaignDetails {
                    title: a.title.or(c.title.clone()).unwrap_or_default(),
                    subject: a.subject.or(c.subject.clone()).unwrap_or_default(),
                    from_name: a.from_name.or(c.from_name.clone()).unwrap_or_default(),
                    from_email: a.from_email.or(c.from_email.clone()).unwrap_or_default(),
                    reply_to: a.reply_to.or(c.reply_to.clone()).unwrap_or_default(),
                    label: a.label.or(c.label.clone()),
                    query_string: a.query_string.or(c.query_string.clone()),
                    track_opens: a.track_opens.unwrap_or(c.opens_tracking.unwrap_or(1) != 0),
                    track_clicks: a.track_clicks.unwrap_or(c.links_tracking.unwrap_or(1) != 0),
                },
            )
            .await
            .map_err(err)?
        } else {
            c
        };
        if a.html.is_some() || a.plain_text.is_some() || a.format.is_some() {
            let regenerate = a.html.is_some() && a.plain_text.is_none();
            c = svc::update_content(
                db,
                &actor,
                id,
                svc::EmailContent {
                    template_json: if a.html.is_some() {
                        None
                    } else {
                        c.template_json.clone()
                    },
                    html: a.html.or(c.html_text.clone()).unwrap_or_default(),
                    plain_text: if regenerate {
                        None
                    } else {
                        a.plain_text.or(c.plain_text.clone())
                    },
                    format: a.format.map_or(c.body_format, Into::into),
                },
            )
            .await
            .map_err(err)?;
        }
        Ok(Json(c.into()))
    }

    #[tool(
        name = "schedule_campaign",
        description = "Schedule a campaign for a future time, to the given audience (or its saved audience).",
        title = "Schedule campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        )
    )]
    pub async fn schedule_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ScheduleArgs>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let id = a.campaign_id.raw();
        let c = svc::get(db, &actor, id).await.map_err(err)?;
        let tz_name = a.timezone.unwrap_or_else(|| "UTC".into());
        let tz = svc::parse_timezone(&tz_name).map_err(err)?;
        let at = svc::parse_send_at(&a.send_at, tz).map_err(err)?;
        let audience = audience_or_saved(a.audience, &c);
        let c = svc::schedule(db, &actor, id, audience, at, &tz_name)
            .await
            .map_err(err)?;
        Ok(Json(c.into()))
    }

    #[tool(
        name = "send_campaign",
        description = "Start sending a campaign now to the given audience (or its saved audience).",
        title = "Send campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    pub async fn send_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SendArgs>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let id = a.campaign_id.raw();
        let c = svc::get(db, &actor, id).await.map_err(err)?;
        let audience = audience_or_saved(a.audience, &c);
        let c = svc::send_now(db, &actor, id, audience).await.map_err(err)?;
        Ok(Json(c.into()))
    }

    #[tool(
        name = "stop_campaign",
        description = "Stop a campaign that is sending.",
        title = "Stop campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn stop_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CampaignArg>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let c = svc::stop(&self.state.db, &actor, a.campaign_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(c.into()))
    }

    #[tool(
        name = "delete_campaign",
        description = "Delete a campaign with its links, send queue and attachments. A sending campaign must be stopped first.",
        title = "Delete campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CampaignArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(
            &self.state.db,
            &actor,
            Path::new(&self.state.config.uploads_dir),
            a.campaign_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "duplicate_campaign",
        description = "Copy a campaign (content, settings, audience, attachments) as a new draft.",
        title = "Duplicate campaign",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn duplicate_campaign(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CampaignArg>,
    ) -> Result<Json<CampaignOut>, ErrorData> {
        let actor = actor(&parts)?;
        let c = svc::duplicate(
            &self.state.db,
            &actor,
            Path::new(&self.state.config.uploads_dir),
            a.campaign_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(c.into()))
    }

    #[tool(
        name = "send_test_email",
        description = "Send a test of a campaign (current content and attachments) to up to 5 addresses.",
        title = "Send test email",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    pub async fn send_test_email(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<TestSendArgs>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        let db = &self.state.db;
        let c = svc::get(db, &actor, a.campaign_id.raw())
            .await
            .map_err(err)?;
        svc::send_test_email(
            db,
            &actor,
            Path::new(&self.state.config.uploads_dir),
            &self.state.config.app_url,
            svc::TestEmail {
                brand_id: c.app.unwrap_or_default(),
                recipients: a.recipients,
                subject: c.subject.clone().unwrap_or_default(),
                html: c.html_text.clone().unwrap_or_default(),
                plain_text: c.plain_text.clone(),
                campaign_id: Some(c.id),
                list_id: a.list_id.map(|l| l.raw()),
                ..Default::default()
            },
        )
        .await
        .map_err(err)?;
        Ok(Json(Ack::ok()))
    }
}
