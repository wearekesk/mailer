//! Campaigns: type, queries, mutations and the `campaignProgress`
//! subscription.

use std::path::Path;
use std::time::Duration;

use async_graphql::futures_util::{Stream, stream};
use async_graphql::{
    Context, Enum, ErrorExtensions, InputObject, Json, Object, Result, SimpleObject, Subscription,
    Upload,
};
use chrono::{DateTime, Utc};

use super::brands::Brand;
use super::connection::{Args, Conn, paginate};
use super::context::{actor, db, state};
use super::lists::List;
use super::reports::CampaignReport;
use super::segments::Segment;
use super::templates::{EmailContentInput, Template};
use crate::auth::Actor;
use crate::database::entities::campaigns;
use crate::services::attachments::StoredAttachment;
use crate::services::campaigns::{self as svc, Audience};
use crate::services::reports::{self as reports_svc, ReportSource};
use crate::services::{authz, scheduler};
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    AresEmail as AresEmailTag, Brand as BrandTag, Campaign as CampaignTag, List as ListTag,
    OpaqueId, Segment as SegmentTag, Subscriber as SubscriberTag, Template as TemplateTag,
};

// ── Shared helpers ───────────────────────────────────────────────────────────

/// Uploads directory from the config.
pub(crate) fn uploads<'a>(ctx: &Context<'a>) -> &'a Path {
    Path::new(&state(ctx).config.uploads_dir)
}

/// Read a multipart upload into memory: `(filename, bytes)`.
pub(crate) async fn read_upload(ctx: &Context<'_>, file: &Upload) -> Result<(String, Vec<u8>)> {
    let v = file.value(ctx)?;
    let filename = v.filename.clone();
    let bytes = tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut buf = Vec::new();
        let mut content = v.content;
        content.read_to_end(&mut buf).map(|_| buf)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok((filename, bytes))
}

/// `AppError` → GraphQL error with the public message and code. Used where
/// the HTTP handler's sanitizer doesn't run (WebSocket subscriptions).
pub(crate) fn public_error(e: AppError) -> async_graphql::Error {
    let code = e.code();
    let field = match &e {
        AppError::Validation { field, .. } => Some(field.clone()),
        _ => None,
    };
    async_graphql::Error::new(e.public_message()).extend_with(|_, ext| {
        ext.set("code", code);
        if let Some(f) = field {
            ext.set("field", f);
        }
    })
}

pub(crate) fn not_found_as_none<T>(r: Result<T, AppError>) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(name = "CampaignStatus")]
pub enum CampaignStatusGql {
    Draft,
    Scheduled,
    Sending,
    Sent,
    Stopped,
}

impl From<svc::CampaignStatus> for CampaignStatusGql {
    fn from(s: svc::CampaignStatus) -> Self {
        match s {
            svc::CampaignStatus::Draft => Self::Draft,
            svc::CampaignStatus::Scheduled => Self::Scheduled,
            svc::CampaignStatus::Sending => Self::Sending,
            svc::CampaignStatus::Sent => Self::Sent,
            svc::CampaignStatus::Stopped => Self::Stopped,
        }
    }
}

impl From<CampaignStatusGql> for svc::CampaignStatus {
    fn from(s: CampaignStatusGql) -> Self {
        match s {
            CampaignStatusGql::Draft => Self::Draft,
            CampaignStatusGql::Scheduled => Self::Scheduled,
            CampaignStatusGql::Sending => Self::Sending,
            CampaignStatusGql::Sent => Self::Sent,
            CampaignStatusGql::Stopped => Self::Stopped,
        }
    }
}

#[derive(SimpleObject)]
pub struct Attachment {
    pub filename: String,
    pub size: i32,
    /// Authenticated download URL.
    pub url: String,
}

impl Attachment {
    pub fn list(base: &str, items: Vec<StoredAttachment>) -> Vec<Self> {
        items
            .into_iter()
            .map(|a| Self {
                url: format!("{base}/attachments/{}", a.filename),
                filename: a.filename,
                size: a.size.min(i32::MAX as u64) as i32,
            })
            .collect()
    }
}

#[derive(SimpleObject)]
pub struct CampaignStats {
    pub recipients: i32,
    pub unique_opens: i32,
    pub unique_clicks: i32,
    /// 0..1
    pub open_rate: f64,
    /// 0..1
    pub click_rate: f64,
    /// False for plain-text campaigns (no tracking pixel).
    pub opens_tracked: bool,
    pub unsubscribed: i32,
    pub bounced: i32,
    pub complained: i32,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum LinkCheckState {
    Ok,
    Broken,
    Unreachable,
}

#[derive(SimpleObject)]
pub struct LinkCheck {
    pub url: String,
    pub state: LinkCheckState,
    pub http_status: Option<i32>,
}

#[derive(SimpleObject, Clone, PartialEq)]
pub struct CampaignProgress {
    pub campaign_id: OpaqueId<CampaignTag>,
    pub status: CampaignStatusGql,
    pub recipients: i32,
    pub to_send: i32,
    pub errors: i32,
    /// 0..1
    pub progress: f64,
}

impl CampaignProgress {
    fn of(c: &campaigns::Model) -> Self {
        let status = svc::status_of(c);
        let recipients = c.recipients.unwrap_or(0);
        let to_send = c.to_send.unwrap_or(0);
        let progress = match status {
            svc::CampaignStatus::Sent => 1.0,
            _ if to_send > 0 => (recipients as f64 / to_send as f64).clamp(0.0, 1.0),
            _ => 0.0,
        };
        Self {
            campaign_id: OpaqueId::new(c.id),
            status: status.into(),
            recipients,
            to_send,
            errors: svc::error_count(c),
            progress,
        }
    }

    fn is_final(&self) -> bool {
        matches!(
            self.status,
            CampaignStatusGql::Sent | CampaignStatusGql::Stopped
        )
    }
}

fn rate(n: i64, of: i32) -> f64 {
    if of <= 0 {
        0.0
    } else {
        (n as f64 / of as f64).min(1.0)
    }
}

fn clamp(n: i64) -> i32 {
    n.clamp(0, i32::MAX as i64) as i32
}

pub struct CampaignAudience(pub i32);

impl CampaignAudience {
    async fn lists_conn(
        &self,
        ctx: &Context<'_>,
        excluded: bool,
        args: Args,
    ) -> Result<Conn<List>> {
        let (db, actor, id) = (db(ctx), actor(ctx)?, self.0);
        paginate(args, |page| async move {
            Ok(svc::audience_lists(db, actor, id, excluded, page)
                .await?
                .map(List))
        })
        .await
    }

    async fn segments_conn(
        &self,
        ctx: &Context<'_>,
        excluded: bool,
        args: Args,
    ) -> Result<Conn<Segment>> {
        let (db, actor, id) = (db(ctx), actor(ctx)?, self.0);
        paginate(args, |page| async move {
            Ok(svc::audience_segments(db, actor, id, excluded, page)
                .await?
                .map(Segment))
        })
        .await
    }
}

#[Object]
impl CampaignAudience {
    async fn lists(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<List>> {
        self.lists_conn(ctx, false, Args::new(after, before, first, last))
            .await
    }

    async fn excluded_lists(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<List>> {
        self.lists_conn(ctx, true, Args::new(after, before, first, last))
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
        self.segments_conn(ctx, false, Args::new(after, before, first, last))
            .await
    }

    async fn excluded_segments(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<Segment>> {
        self.segments_conn(ctx, true, Args::new(after, before, first, last))
            .await
    }
}

pub struct Campaign(pub campaigns::Model);

impl Campaign {
    fn token(&self) -> OpaqueId<CampaignTag> {
        OpaqueId::new(self.0.id)
    }
}

#[Object]
impl Campaign {
    async fn id(&self) -> OpaqueId<CampaignTag> {
        self.token()
    }

    async fn brand(&self, ctx: &Context<'_>) -> Result<Brand> {
        let b = authz::brand(db(ctx), actor(ctx)?, self.0.app.unwrap_or_default()).await?;
        Ok(Brand(b))
    }

    /// Internal name.
    async fn title(&self) -> &str {
        self.0.title.as_deref().unwrap_or_default()
    }

    async fn label(&self) -> Option<&str> {
        self.0.label.as_deref().filter(|s| !s.is_empty())
    }

    async fn subject(&self) -> &str {
        self.0.subject.as_deref().unwrap_or_default()
    }

    async fn from_name(&self) -> &str {
        self.0.from_name.as_deref().unwrap_or_default()
    }

    async fn from_email(&self) -> &str {
        self.0.from_email.as_deref().unwrap_or_default()
    }

    async fn reply_to(&self) -> &str {
        self.0.reply_to.as_deref().unwrap_or_default()
    }

    async fn status(&self) -> CampaignStatusGql {
        svc::status_of(&self.0).into()
    }

    async fn html(&self) -> Option<&str> {
        self.0.html_text.as_deref()
    }

    /// Which body parts are sent.
    async fn format(&self) -> crate::graphql::common::EmailFormat {
        self.0.body_format.into()
    }

    async fn plain_text(&self) -> Option<&str> {
        self.0.plain_text.as_deref()
    }

    async fn template_json(&self) -> Option<Json<serde_json::Value>> {
        self.0.template_json.clone().map(Json)
    }

    /// Version history, newest first.
    async fn versions(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<super::connection::Conn<super::content_versions::ContentVersion>> {
        super::content_versions::versions(
            ctx,
            crate::services::content_versions::Owner::campaign(self.0.id),
            super::connection::Args::new(after, before, first, last),
        )
        .await
    }

    async fn query_string(&self) -> Option<&str> {
        self.0.query_string.as_deref().filter(|s| !s.is_empty())
    }

    async fn track_opens(&self) -> bool {
        self.0.opens_tracking.unwrap_or(1) != 0
    }

    async fn track_clicks(&self) -> bool {
        self.0.links_tracking.unwrap_or(1) != 0
    }

    async fn audience(&self) -> CampaignAudience {
        CampaignAudience(self.0.id)
    }

    async fn scheduled_at(&self) -> Option<DateTime<Utc>> {
        svc::scheduled_at(&self.0)
    }

    async fn timezone(&self) -> Option<&str> {
        self.0
            .timezone
            .as_deref()
            .filter(|t| !t.is_empty() && *t != "0")
    }

    async fn sent_at(&self) -> Option<DateTime<Utc>> {
        svc::sent_at(&self.0)
    }

    async fn created_at(&self) -> Option<DateTime<Utc>> {
        svc::created_at(&self.0)
    }

    /// Delivered so far.
    async fn recipients(&self) -> i32 {
        self.0.recipients.unwrap_or(0)
    }

    /// Total target.
    async fn to_send(&self) -> i32 {
        self.0.to_send.unwrap_or(0)
    }

    async fn stats(&self, ctx: &Context<'_>) -> Result<CampaignStats> {
        let (c, s) = reports_svc::stats(db(ctx), actor(ctx)?, self.0.id).await?;
        let recipients = c.recipients.unwrap_or(0);
        Ok(CampaignStats {
            recipients,
            unique_opens: clamp(s.unique_opens),
            unique_clicks: clamp(s.unique_clicks),
            open_rate: rate(s.unique_opens, recipients),
            click_rate: rate(s.unique_clicks, recipients),
            opens_tracked: c.body_format.tracks_opens(),
            unsubscribed: clamp(s.unsubscribed),
            bounced: clamp(s.bounced),
            complained: clamp(s.complained),
        })
    }

    async fn report(&self, ctx: &Context<'_>) -> Result<CampaignReport> {
        CampaignReport::load(ctx, ReportSource::Campaign(self.0.id)).await
    }

    async fn attachments(&self, ctx: &Context<'_>) -> Result<Vec<Attachment>> {
        let items = svc::attachments(db(ctx), actor(ctx)?, uploads(ctx), self.0.id).await?;
        Ok(Attachment::list(
            &format!("/files/campaigns/{}", self.token()),
            items,
        ))
    }

    /// Broken-link checks were dismissed by the user.
    async fn ignore_link_checks(&self) -> bool {
        self.0.ignore_checks.unwrap_or(0) == 1
    }

    /// GET /files/campaigns/{id}/preview
    async fn preview_url(&self) -> String {
        format!("/files/campaigns/{}/preview", self.token())
    }

    /// Public "view in browser" URL (generic recipient), once sending started.
    async fn web_version_url(&self, ctx: &Context<'_>) -> Option<String> {
        match svc::status_of(&self.0) {
            svc::CampaignStatus::Sending
            | svc::CampaignStatus::Sent
            | svc::CampaignStatus::Stopped => Some(format!(
                "{}/w/{}/{}",
                state(ctx).config.app_url.trim_end_matches('/'),
                self.token(),
                OpaqueId::<SubscriberTag>::new(0)
            )),
            _ => None,
        }
    }
}

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct AudienceInput {
    pub list_ids: Vec<OpaqueId<ListTag>>,
    #[graphql(default_with = "Some(Vec::new())")]
    pub excluded_list_ids: Option<Vec<OpaqueId<ListTag>>>,
    #[graphql(default_with = "Some(Vec::new())")]
    pub segment_ids: Option<Vec<OpaqueId<SegmentTag>>>,
    #[graphql(default_with = "Some(Vec::new())")]
    pub excluded_segment_ids: Option<Vec<OpaqueId<SegmentTag>>>,
}

impl From<AudienceInput> for Audience {
    fn from(a: AudienceInput) -> Self {
        let raw = |v: Option<Vec<OpaqueId<ListTag>>>| {
            v.unwrap_or_default().iter().map(|i| i.raw()).collect()
        };
        let raw_s = |v: Option<Vec<OpaqueId<SegmentTag>>>| {
            v.unwrap_or_default().iter().map(|i| i.raw()).collect()
        };
        Audience {
            lists: a.list_ids.iter().map(|i| i.raw()).collect(),
            excluded_lists: raw(a.excluded_list_ids),
            segments: raw_s(a.segment_ids),
            excluded_segments: raw_s(a.excluded_segment_ids),
        }
    }
}

#[derive(InputObject)]
pub struct CreateCampaignInput {
    pub title: String,
    pub subject: String,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: String,
    pub label: Option<String>,
    /// Start from a template's content.
    pub template_id: Option<OpaqueId<TemplateTag>>,
}

#[derive(InputObject)]
pub struct UpdateCampaignInput {
    pub title: String,
    pub subject: String,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: String,
    pub label: Option<String>,
    pub query_string: Option<String>,
    pub track_opens: bool,
    pub track_clicks: bool,
}

#[derive(InputObject)]
pub struct ScheduleCampaignInput {
    pub audience: AudienceInput,
    pub send_at: DateTime<Utc>,
    /// IANA timezone the user picked, kept for display.
    pub timezone: String,
}

#[derive(InputObject)]
pub struct SendTestEmailInput {
    pub brand_id: OpaqueId<BrandTag>,
    /// Max 5 recipients; validated server-side.
    pub recipients: Vec<String>,
    pub subject: String,
    #[graphql(default)]
    pub html: String,
    pub plain_text: Option<String>,
    /// Defaults to `BOTH`.
    #[graphql(default)]
    pub format: crate::graphql::common::EmailFormat,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    /// When set, attachments and from/reply-to come from the campaign.
    pub campaign_id: Option<OpaqueId<CampaignTag>>,
    pub ares_email_id: Option<OpaqueId<AresEmailTag>>,
    /// Personalize with this list's custom fields/sample subscriber.
    pub list_id: Option<OpaqueId<ListTag>>,
}

pub(crate) fn content_of(c: EmailContentInput) -> svc::EmailContent {
    svc::EmailContent {
        template_json: c.template_json.map(|j| j.0),
        html: c.html,
        plain_text: c.plain_text,
        format: c.format.into(),
    }
}

// ── Query ────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct CampaignsQuery;

#[Object]
impl CampaignsQuery {
    async fn campaign(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<Option<Campaign>> {
        Ok(not_found_as_none(svc::get(db(ctx), actor(ctx)?, id.raw()).await)?.map(Campaign))
    }

    /// Recipient estimate for a campaign audience (deduplicated, active only,
    /// suppression applied).
    async fn audience_size(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        audience: AudienceInput,
    ) -> Result<i32> {
        let n = svc::audience_size(db(ctx), actor(ctx)?, brand_id.raw(), audience.into()).await?;
        Ok(clamp(n))
    }

    /// Check every link in the campaign HTML.
    async fn check_campaign_links(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<Vec<LinkCheck>> {
        Ok(svc::check_links(db(ctx), actor(ctx)?, id.raw())
            .await?
            .into_iter()
            .map(|c| LinkCheck {
                url: c.url,
                state: match c.state {
                    svc::LinkState::Ok => LinkCheckState::Ok,
                    svc::LinkState::Broken => LinkCheckState::Broken,
                    svc::LinkState::Unreachable => LinkCheckState::Unreachable,
                },
                http_status: c.http_status.map(i32::from),
            })
            .collect())
    }

    /// Compile MJML to HTML with mrml. Used by the Templatical render provider.
    async fn compile_mjml(&self, ctx: &Context<'_>, mjml: String) -> Result<String> {
        Ok(svc::compile_mjml(actor(ctx)?, &mjml)?)
    }
}

// ── Mutation ─────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct CampaignsMutation;

#[Object]
impl CampaignsMutation {
    async fn create_campaign(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        input: CreateCampaignInput,
    ) -> Result<Campaign> {
        let c = svc::create(
            db(ctx),
            actor(ctx)?,
            brand_id.raw(),
            svc::CreateCampaign {
                title: input.title,
                subject: input.subject,
                from_name: input.from_name,
                from_email: input.from_email,
                reply_to: input.reply_to,
                label: input.label,
                template_id: input.template_id.map(|t| t.raw()),
            },
        )
        .await?;
        Ok(Campaign(c))
    }

    async fn update_campaign(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        input: UpdateCampaignInput,
    ) -> Result<Campaign> {
        let c = svc::update(
            db(ctx),
            actor(ctx)?,
            id.raw(),
            svc::CampaignDetails {
                title: input.title,
                subject: input.subject,
                from_name: input.from_name,
                from_email: input.from_email,
                reply_to: input.reply_to,
                label: input.label,
                query_string: input.query_string,
                track_opens: input.track_opens,
                track_clicks: input.track_clicks,
            },
        )
        .await?;
        Ok(Campaign(c))
    }

    async fn update_campaign_content(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        content: EmailContentInput,
    ) -> Result<Campaign> {
        let c = svc::update_content(db(ctx), actor(ctx)?, id.raw(), content_of(content)).await?;
        Ok(Campaign(c))
    }

    /// Save the audience without sending (draft).
    async fn update_campaign_audience(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        audience: AudienceInput,
    ) -> Result<Campaign> {
        let c = svc::update_audience(db(ctx), actor(ctx)?, id.raw(), audience.into()).await?;
        Ok(Campaign(c))
    }

    async fn duplicate_campaign(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<Campaign> {
        let c = svc::duplicate(db(ctx), actor(ctx)?, uploads(ctx), id.raw()).await?;
        Ok(Campaign(c))
    }

    async fn delete_campaign(&self, ctx: &Context<'_>, id: OpaqueId<CampaignTag>) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, uploads(ctx), id.raw()).await?;
        Ok(true)
    }

    async fn schedule_campaign(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        input: ScheduleCampaignInput,
    ) -> Result<Campaign> {
        let c = svc::schedule(
            db(ctx),
            actor(ctx)?,
            id.raw(),
            input.audience.into(),
            input.send_at,
            &input.timezone,
        )
        .await?;
        Ok(Campaign(c))
    }

    async fn unschedule_campaign(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<Campaign> {
        Ok(Campaign(
            svc::unschedule(db(ctx), actor(ctx)?, id.raw()).await?,
        ))
    }

    async fn send_campaign_now(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        audience: AudienceInput,
    ) -> Result<Campaign> {
        let c = svc::send_now(db(ctx), actor(ctx)?, id.raw(), audience.into()).await?;
        Ok(Campaign(c))
    }

    async fn stop_campaign(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<Campaign> {
        Ok(Campaign(svc::stop(db(ctx), actor(ctx)?, id.raw()).await?))
    }

    async fn dismiss_link_checks(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<Campaign> {
        Ok(Campaign(
            svc::dismiss_link_checks(db(ctx), actor(ctx)?, id.raw()).await?,
        ))
    }

    async fn upload_campaign_attachment(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        file: Upload,
    ) -> Result<Vec<Attachment>> {
        let (name, bytes) = read_upload(ctx, &file).await?;
        let items =
            svc::upload_attachment(db(ctx), actor(ctx)?, uploads(ctx), id.raw(), &name, &bytes)
                .await?;
        Ok(Attachment::list(&format!("/files/campaigns/{id}"), items))
    }

    async fn delete_campaign_attachment(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        filename: String,
    ) -> Result<Vec<Attachment>> {
        let items =
            svc::delete_attachment(db(ctx), actor(ctx)?, uploads(ctx), id.raw(), &filename).await?;
        Ok(Attachment::list(&format!("/files/campaigns/{id}"), items))
    }

    async fn save_campaign_as_template(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
        name: String,
    ) -> Result<Template> {
        Ok(Template(
            svc::save_as_template(db(ctx), actor(ctx)?, id.raw(), &name).await?,
        ))
    }

    /// Fetch remote HTML (server-side, SSRF-guarded) for import.
    async fn fetch_html_from_url(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        url: String,
    ) -> Result<String> {
        Ok(svc::fetch_html_from_url(db(ctx), actor(ctx)?, brand_id.raw(), &url).await?)
    }

    /// Read an uploaded .html file for import.
    async fn read_html_upload(&self, ctx: &Context<'_>, file: Upload) -> Result<String> {
        let actor = actor(ctx)?;
        let (_, bytes) = read_upload(ctx, &file).await?;
        Ok(svc::read_html_upload(actor, &bytes)?)
    }

    async fn send_test_email(&self, ctx: &Context<'_>, input: SendTestEmailInput) -> Result<bool> {
        svc::send_test_email(
            db(ctx),
            actor(ctx)?,
            uploads(ctx),
            &state(ctx).config.app_url,
            svc::TestEmail {
                brand_id: input.brand_id.raw(),
                recipients: input.recipients,
                subject: input.subject,
                html: input.html,
                plain_text: input.plain_text,
                format: input.format.into(),
                from_name: input.from_name,
                from_email: input.from_email,
                reply_to: input.reply_to,
                campaign_id: input.campaign_id.map(|i| i.raw()),
                ares_email_id: input.ares_email_id.map(|i| i.raw()),
                list_id: input.list_id.map(|i| i.raw()),
            },
        )
        .await?;
        Ok(true)
    }

    /// Clear a stuck scheduler lock (main users only).
    async fn reset_scheduler_lock(&self, ctx: &Context<'_>) -> Result<bool> {
        scheduler::reset_lock(db(ctx), actor(ctx)?).await?;
        Ok(true)
    }
}

// ── Subscription ─────────────────────────────────────────────────────────────

const PROGRESS_POLL: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct CampaignsSubscription;

#[Subscription]
impl CampaignsSubscription {
    /// Live send progress; completes when the campaign reaches SENT or STOPPED.
    async fn campaign_progress(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<CampaignTag>,
    ) -> Result<impl Stream<Item = CampaignProgress> + use<>> {
        let actor: Actor = actor(ctx).map_err(public_error)?.clone();
        let db = db(ctx).clone();
        // Authorize once; the stream then polls the row.
        let first = svc::get(&db, &actor, id.raw())
            .await
            .map_err(public_error)?;
        // Held by the stream: released when it ends or the socket closes.
        let slot = super::ws::SubscriptionSlot::acquire(&actor).map_err(public_error)?;
        let first = CampaignProgress::of(&first);
        let raw = id.raw();
        Ok(stream::unfold(
            (Some(first), None::<CampaignProgress>, false),
            move |(pending, last, done)| {
                let db = db.clone();
                let _slot = &slot;
                async move {
                    if done {
                        return None;
                    }
                    if let Some(p) = pending {
                        let fin = p.is_final();
                        return Some((p.clone(), (None, Some(p), fin)));
                    }
                    loop {
                        tokio::time::sleep(PROGRESS_POLL).await;
                        let row = svc::reload(&db, raw).await.ok()?;
                        let p = CampaignProgress::of(&row);
                        if last.as_ref() != Some(&p) {
                            let fin = p.is_final();
                            return Some((p.clone(), (None, Some(p), fin)));
                        }
                    }
                }
            },
        ))
    }
}
