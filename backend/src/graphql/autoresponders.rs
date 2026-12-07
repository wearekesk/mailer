//! Autoresponders and autoresponder emails.

use async_graphql::{Context, Enum, InputObject, Json, Object, Result, Upload};

use super::campaigns::{Attachment, content_of, not_found_as_none, read_upload, uploads};
use super::connection::{Args, Conn, paginate};
use super::context::{actor, db};
use super::lists::List;
use super::reports::CampaignReport;
use super::segments::Segment;
use super::templates::EmailContentInput;
use crate::database::entities::{ares, ares_emails};
use crate::services::autoresponders::{self as svc, AresType};
use crate::services::reports::ReportSource;
use crate::utils::opaque_id::{
    AresEmail as AresEmailTag, Autoresponder as AutoresponderTag, List as ListTag, OpaqueId,
    Segment as SegmentTag,
};

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum AutoresponderType {
    /// Sent relative to the subscribe date.
    Signup,
    /// Sent relative to a DATE custom field (e.g. birthday).
    CustomFieldDate,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum DelayUnit {
    Minutes,
    Hours,
    Days,
    Weeks,
    Months,
}

impl From<svc::DelayUnit> for DelayUnit {
    fn from(u: svc::DelayUnit) -> Self {
        match u {
            svc::DelayUnit::Minutes => Self::Minutes,
            svc::DelayUnit::Hours => Self::Hours,
            svc::DelayUnit::Days => Self::Days,
            svc::DelayUnit::Weeks => Self::Weeks,
            svc::DelayUnit::Months => Self::Months,
        }
    }
}

impl From<DelayUnit> for svc::DelayUnit {
    fn from(u: DelayUnit) -> Self {
        match u {
            DelayUnit::Minutes => Self::Minutes,
            DelayUnit::Hours => Self::Hours,
            DelayUnit::Days => Self::Days,
            DelayUnit::Weeks => Self::Weeks,
            DelayUnit::Months => Self::Months,
        }
    }
}

pub struct Autoresponder(pub ares::Model);

#[Object]
impl Autoresponder {
    async fn id(&self) -> OpaqueId<AutoresponderTag> {
        OpaqueId::new(self.0.id)
    }

    async fn name(&self) -> &str {
        self.0.name.as_deref().unwrap_or_default()
    }

    async fn list(&self, ctx: &Context<'_>) -> Result<List> {
        let (_, l) = svc::get(db(ctx), actor(ctx)?, self.0.id).await?;
        Ok(List(l))
    }

    #[graphql(name = "type")]
    async fn kind(&self) -> AutoresponderType {
        match AresType::of(&self.0) {
            AresType::Signup => AutoresponderType::Signup,
            AresType::CustomFieldDate => AutoresponderType::CustomFieldDate,
        }
    }

    async fn custom_field(&self) -> Option<&str> {
        self.0.custom_field.as_deref().filter(|s| !s.is_empty())
    }

    async fn emails(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<AutoresponderEmail>> {
        let (db, actor, id) = (db(ctx), actor(ctx)?, self.0.id);
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(svc::list_emails(db, actor, id, page)
                .await?
                .map(AutoresponderEmail))
        })
        .await
    }
}

pub struct AutoresponderEmail(pub ares_emails::Model);

impl AutoresponderEmail {
    fn token(&self) -> OpaqueId<AresEmailTag> {
        OpaqueId::new(self.0.id)
    }

    async fn segments_conn(
        &self,
        ctx: &Context<'_>,
        excluded: bool,
        args: Args,
    ) -> Result<Conn<Segment>> {
        let (db, actor, id) = (db(ctx), actor(ctx)?, self.0.id);
        paginate(args, |page| async move {
            Ok(svc::email_segments(db, actor, id, excluded, page)
                .await?
                .map(Segment))
        })
        .await
    }
}

#[Object]
impl AutoresponderEmail {
    async fn id(&self) -> OpaqueId<AresEmailTag> {
        self.token()
    }

    async fn autoresponder(&self, ctx: &Context<'_>) -> Result<Autoresponder> {
        let (_, a, _) = svc::get_email(db(ctx), actor(ctx)?, self.0.id).await?;
        Ok(Autoresponder(a))
    }

    async fn subject(&self) -> &str {
        self.0.title.as_deref().unwrap_or_default()
    }

    async fn from_name(&self) -> Option<&str> {
        self.0.from_name.as_deref().filter(|s| !s.is_empty())
    }

    async fn from_email(&self) -> Option<&str> {
        self.0.from_email.as_deref().filter(|s| !s.is_empty())
    }

    async fn reply_to(&self) -> Option<&str> {
        self.0.reply_to.as_deref().filter(|s| !s.is_empty())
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
            crate::services::content_versions::Owner::ares_email(self.0.id),
            super::connection::Args::new(after, before, first, last),
        )
        .await
    }

    /// 0 = immediately.
    async fn delay_amount(&self) -> i32 {
        svc::parse_delay(self.0.time_condition.as_deref().unwrap_or("")).0
    }

    async fn delay_unit(&self) -> DelayUnit {
        svc::parse_delay(self.0.time_condition.as_deref().unwrap_or(""))
            .1
            .into()
    }

    async fn timezone(&self) -> Option<&str> {
        self.0.timezone.as_deref().filter(|s| !s.is_empty())
    }

    async fn enabled(&self) -> bool {
        self.0.enabled.unwrap_or(0) == 1
    }

    async fn track_opens(&self) -> bool {
        self.0.opens_tracking.unwrap_or(1) != 0
    }

    async fn track_clicks(&self) -> bool {
        self.0.links_tracking.unwrap_or(1) != 0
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

    async fn attachments(&self, ctx: &Context<'_>) -> Result<Vec<Attachment>> {
        let items = svc::attachments(db(ctx), actor(ctx)?, uploads(ctx), self.0.id).await?;
        Ok(Attachment::list(
            &format!("/files/autoresponder-emails/{}", self.token()),
            items,
        ))
    }

    async fn recipients(&self) -> i32 {
        self.0.recipients.unwrap_or(0)
    }

    async fn report(&self, ctx: &Context<'_>) -> Result<CampaignReport> {
        CampaignReport::load(ctx, ReportSource::AresEmail(self.0.id)).await
    }

    async fn preview_url(&self) -> String {
        format!("/files/autoresponder-emails/{}/preview", self.token())
    }
}

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateAutoresponderInput {
    pub list_id: OpaqueId<ListTag>,
    pub name: String,
    #[graphql(name = "type")]
    pub kind: AutoresponderType,
    pub custom_field: Option<String>,
}

#[derive(InputObject)]
pub struct AutoresponderEmailInput {
    pub subject: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub delay_amount: i32,
    pub delay_unit: DelayUnit,
    pub timezone: Option<String>,
    pub track_opens: bool,
    pub track_clicks: bool,
    pub segment_ids: Option<Vec<OpaqueId<SegmentTag>>>,
    pub excluded_segment_ids: Option<Vec<OpaqueId<SegmentTag>>>,
    pub content: Option<EmailContentInput>,
}

impl From<AutoresponderEmailInput> for svc::EmailInput {
    fn from(i: AutoresponderEmailInput) -> Self {
        let raw = |v: Option<Vec<OpaqueId<SegmentTag>>>| {
            v.map(|v| v.iter().map(|s| s.raw()).collect::<Vec<_>>())
        };
        svc::EmailInput {
            subject: i.subject,
            from_name: i.from_name,
            from_email: i.from_email,
            reply_to: i.reply_to,
            delay_amount: i.delay_amount,
            delay_unit: i.delay_unit.into(),
            timezone: i.timezone,
            track_opens: i.track_opens,
            track_clicks: i.track_clicks,
            segment_ids: raw(i.segment_ids),
            excluded_segment_ids: raw(i.excluded_segment_ids),
            content: i.content.map(content_of),
        }
    }
}

// ── Query / Mutation ─────────────────────────────────────────────────────────

#[derive(Default)]
pub struct AutorespondersQuery;

#[Object]
impl AutorespondersQuery {
    async fn autoresponder(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AutoresponderTag>,
    ) -> Result<Option<Autoresponder>> {
        Ok(
            not_found_as_none(svc::get(db(ctx), actor(ctx)?, id.raw()).await)?
                .map(|(a, _)| Autoresponder(a)),
        )
    }

    async fn autoresponder_email(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
    ) -> Result<Option<AutoresponderEmail>> {
        Ok(
            not_found_as_none(svc::get_email(db(ctx), actor(ctx)?, id.raw()).await)?
                .map(|(e, _, _)| AutoresponderEmail(e)),
        )
    }
}

#[derive(Default)]
pub struct AutorespondersMutation;

#[Object]
impl AutorespondersMutation {
    async fn create_autoresponder(
        &self,
        ctx: &Context<'_>,
        input: CreateAutoresponderInput,
    ) -> Result<Autoresponder> {
        let a = svc::create(
            db(ctx),
            actor(ctx)?,
            svc::CreateAutoresponder {
                list_id: input.list_id.raw(),
                name: input.name,
                kind: Some(match input.kind {
                    AutoresponderType::Signup => AresType::Signup,
                    AutoresponderType::CustomFieldDate => AresType::CustomFieldDate,
                }),
                custom_field: input.custom_field,
            },
        )
        .await?;
        Ok(Autoresponder(a))
    }

    async fn rename_autoresponder(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AutoresponderTag>,
        name: String,
    ) -> Result<Autoresponder> {
        Ok(Autoresponder(
            svc::rename(db(ctx), actor(ctx)?, id.raw(), &name).await?,
        ))
    }

    async fn delete_autoresponder(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AutoresponderTag>,
    ) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, uploads(ctx), id.raw()).await?;
        Ok(true)
    }

    async fn create_autoresponder_email(
        &self,
        ctx: &Context<'_>,
        autoresponder_id: OpaqueId<AutoresponderTag>,
        input: AutoresponderEmailInput,
    ) -> Result<AutoresponderEmail> {
        let e =
            svc::create_email(db(ctx), actor(ctx)?, autoresponder_id.raw(), input.into()).await?;
        Ok(AutoresponderEmail(e))
    }

    async fn update_autoresponder_email(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
        input: AutoresponderEmailInput,
    ) -> Result<AutoresponderEmail> {
        let e = svc::update_email(db(ctx), actor(ctx)?, id.raw(), input.into()).await?;
        Ok(AutoresponderEmail(e))
    }

    async fn update_autoresponder_email_content(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
        content: EmailContentInput,
    ) -> Result<AutoresponderEmail> {
        let e =
            svc::update_email_content(db(ctx), actor(ctx)?, id.raw(), content_of(content)).await?;
        Ok(AutoresponderEmail(e))
    }

    async fn set_autoresponder_email_enabled(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
        enabled: bool,
    ) -> Result<AutoresponderEmail> {
        let e = svc::set_email_enabled(db(ctx), actor(ctx)?, id.raw(), enabled).await?;
        Ok(AutoresponderEmail(e))
    }

    async fn duplicate_autoresponder_email(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
    ) -> Result<AutoresponderEmail> {
        let e = svc::duplicate_email(db(ctx), actor(ctx)?, uploads(ctx), id.raw()).await?;
        Ok(AutoresponderEmail(e))
    }

    async fn delete_autoresponder_email(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
    ) -> Result<bool> {
        svc::delete_email(db(ctx), actor(ctx)?, uploads(ctx), id.raw()).await?;
        Ok(true)
    }

    async fn upload_autoresponder_attachment(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
        file: Upload,
    ) -> Result<Vec<Attachment>> {
        let (name, bytes) = read_upload(ctx, &file).await?;
        let items =
            svc::upload_attachment(db(ctx), actor(ctx)?, uploads(ctx), id.raw(), &name, &bytes)
                .await?;
        Ok(Attachment::list(
            &format!("/files/autoresponder-emails/{id}"),
            items,
        ))
    }

    async fn delete_autoresponder_attachment(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<AresEmailTag>,
        filename: String,
    ) -> Result<Vec<Attachment>> {
        let items =
            svc::delete_attachment(db(ctx), actor(ctx)?, uploads(ctx), id.raw(), &filename).await?;
        Ok(Attachment::list(
            &format!("/files/autoresponder-emails/{id}"),
            items,
        ))
    }
}
