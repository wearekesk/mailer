//! Lists: type, custom fields, embed codes, list emails, housekeeping.

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject};

use super::brands::{Brand, DailyStat, clamp};
use super::common::BulkResult;
use super::connection::{Args, Conn, paginate};
use super::context::{actor, db, state};
use super::segments::Segment;
use super::subscribers::{ImportJob, Subscriber, SubscriberStatusFilter};
use crate::database::entities::lists;
use crate::services::{
    embed, housekeeping, lists as svc, public, segments as segments_svc, subscribers as subs_svc,
};
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{Brand as BrandTag, List as ListTag, OpaqueId};

// ── Types ────────────────────────────────────────────────────────────────────

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum CustomFieldType {
    Text,
    Date,
}

impl From<svc::CustomFieldType> for CustomFieldType {
    fn from(k: svc::CustomFieldType) -> Self {
        match k {
            svc::CustomFieldType::Text => Self::Text,
            svc::CustomFieldType::Date => Self::Date,
        }
    }
}

impl From<CustomFieldType> for svc::CustomFieldType {
    fn from(k: CustomFieldType) -> Self {
        match k {
            CustomFieldType::Text => Self::Text,
            CustomFieldType::Date => Self::Date,
        }
    }
}

#[derive(SimpleObject)]
pub struct CustomField {
    pub name: String,
    #[graphql(name = "type")]
    pub kind: CustomFieldType,
}

impl From<svc::CustomField> for CustomField {
    fn from(f: svc::CustomField) -> Self {
        Self {
            name: f.name,
            kind: f.kind.into(),
        }
    }
}

#[derive(SimpleObject)]
pub struct ListCounts {
    pub active: i32,
    pub unconfirmed: i32,
    pub unsubscribed: i32,
    pub bounced: i32,
    pub soft_bounced: i32,
    pub complained: i32,
    pub total: i32,
}

#[derive(SimpleObject)]
pub struct ListEmailSettings {
    pub enabled: bool,
    pub subject: Option<String>,
    /// HTML body.
    pub body: Option<String>,
    /// Confirmation email of a double opt-in list whose custom body has no
    /// `{{ links.confirm }}` / `[confirmation_link]` (subscribers can't
    /// confirm). Always false for the other list emails.
    pub missing_confirmation_link: bool,
}

#[derive(SimpleObject)]
pub struct ListEmbed {
    /// Public hosted subscribe page (Next.js /subscribe/[listToken]).
    pub subscribe_url: String,
    /// Copy-paste HTML form posting to the public subscribe endpoint.
    pub html_form: String,
    /// Copy-paste iframe embed.
    pub iframe: String,
}

#[derive(SimpleObject)]
pub struct MergeTag {
    pub label: String,
    /// Token as written in content, e.g. `[Name]` or `[unsubscribe]`.
    pub value: String,
    pub group: String,
    pub description: Option<String>,
    /// Example value for previews.
    pub sample: Option<String>,
}

// ── List ─────────────────────────────────────────────────────────────────────

pub struct List(pub lists::Model);

fn on(v: Option<i16>) -> bool {
    v.unwrap_or(0) == 1
}

#[Object]
impl List {
    async fn id(&self) -> OpaqueId<ListTag> {
        OpaqueId::new(self.0.id)
    }

    async fn brand(&self, ctx: &Context<'_>) -> Result<Brand> {
        Ok(Brand(svc::brand_of(db(ctx), actor(ctx)?, &self.0).await?))
    }

    async fn name(&self) -> &str {
        self.0.name.as_deref().unwrap_or_default()
    }

    async fn hidden(&self) -> bool {
        on(self.0.hide)
    }

    async fn double_opt_in(&self) -> bool {
        on(self.0.opt_in)
    }

    async fn counts(&self, ctx: &Context<'_>) -> Result<ListCounts> {
        let c = svc::counts(db(ctx), actor(ctx)?, &self.0).await?;
        Ok(ListCounts {
            active: clamp(c.active),
            unconfirmed: clamp(c.unconfirmed),
            unsubscribed: clamp(c.unsubscribed),
            bounced: clamp(c.bounced),
            soft_bounced: clamp(c.soft_bounced),
            complained: clamp(c.complained),
            total: clamp(c.total),
        })
    }

    async fn custom_fields(&self) -> Vec<CustomField> {
        svc::custom_fields_of(&self.0)
            .into_iter()
            .map(Into::into)
            .collect()
    }

    /// Redirect after successful single opt-in subscribe.
    async fn subscribed_url(&self) -> Option<&str> {
        self.0.subscribed_url.as_deref()
    }

    /// Redirect after double opt-in confirmation.
    async fn confirm_url(&self) -> Option<&str> {
        self.0.confirm_url.as_deref()
    }

    async fn already_subscribed_url(&self) -> Option<&str> {
        self.0.already_subscribed_url.as_deref()
    }

    async fn unsubscribed_url(&self) -> Option<&str> {
        self.0.unsubscribed_url.as_deref()
    }

    async fn no_consent_url(&self) -> Option<&str> {
        self.0.no_consent_url.as_deref()
    }

    async fn reconsent_success_url(&self) -> Option<&str> {
        self.0.reconsent_success_url.as_deref()
    }

    async fn confirmation_email(&self) -> ListEmailSettings {
        ListEmailSettings {
            enabled: on(self.0.opt_in),
            subject: self.0.confirmation_subject.clone(),
            body: self.0.confirmation_email.clone(),
            missing_confirmation_link: on(self.0.opt_in)
                && !crate::services::list_emails::has_confirmation_link(
                    self.0.confirmation_email.as_deref(),
                ),
        }
    }

    async fn thank_you_email(&self) -> ListEmailSettings {
        ListEmailSettings {
            enabled: on(self.0.thankyou),
            subject: self.0.thankyou_subject.clone(),
            body: self.0.thankyou_message.clone(),
            missing_confirmation_link: false,
        }
    }

    async fn goodbye_email(&self) -> ListEmailSettings {
        ListEmailSettings {
            enabled: on(self.0.goodbye),
            subject: self.0.goodbye_subject.clone(),
            body: self.0.goodbye_message.clone(),
            missing_confirmation_link: false,
        }
    }

    /// Unsubscribing from this list unsubscribes from all lists in the brand.
    async fn unsubscribe_from_all_lists(&self) -> bool {
        on(self.0.unsubscribe_all_list)
    }

    /// Require an explicit confirmation click before unsubscribing.
    async fn unsubscribe_confirm(&self) -> bool {
        on(self.0.unsubscribe_confirm)
    }

    async fn gdpr_enabled(&self) -> bool {
        on(self.0.gdpr_enabled)
    }

    async fn marketing_permission(&self) -> Option<&str> {
        self.0.marketing_permission.as_deref()
    }

    async fn what_to_expect(&self) -> Option<&str> {
        self.0.what_to_expect.as_deref()
    }

    async fn embed(&self, ctx: &Context<'_>) -> Result<ListEmbed> {
        let brand = svc::brand_of(db(ctx), actor(ctx)?, &self.0).await?;
        let e = embed::EmbedSettings::from_models(
            &brand,
            &self.0,
            &public::public_base(&state(ctx).config),
        );
        Ok(ListEmbed {
            html_form: e.html_form_code(),
            iframe: e.iframe_code(),
            subscribe_url: e.hosted_url,
        })
    }

    async fn growth(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "Some(30)")] days: Option<i32>,
    ) -> Result<Vec<DailyStat>> {
        let days = days.unwrap_or(30).clamp(1, 366) as i64;
        Ok(svc::growth(db(ctx), actor(ctx)?, &self.0, days)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Subscribers per country (`subscribers.country`, `??` when unknown),
    /// most common first.
    async fn locations(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 50)] first: Option<i32>,
    ) -> Result<Vec<super::reports::CountryCount>> {
        Ok(
            svc::locations(db(ctx), actor(ctx)?, self.0.id, first.unwrap_or(50))
                .await?
                .into_iter()
                .map(|(country, n)| super::reports::CountryCount {
                    country,
                    count: n.clamp(0, i32::MAX as i64) as i32,
                })
                .collect(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn subscribers(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        #[graphql(default_with = "Some(SubscriberStatusFilter::All)")] status: Option<
            SubscriberStatusFilter,
        >,
        search: Option<String>,
    ) -> Result<Conn<Subscriber>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let list_id = self.0.id;
        let status = status.unwrap_or(SubscriberStatusFilter::All).into();
        paginate(Args::new(after, before, first, last), |page| {
            let search = search.clone();
            async move {
                Ok(
                    subs_svc::list(db, actor, list_id, status, search.as_deref(), page)
                        .await?
                        .map(Subscriber),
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
        let list_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(segments_svc::list_for_list(db, actor, list_id, page)
                .await?
                .map(Segment))
        })
        .await
    }

    /// Merge tags available for this list (built-ins + custom fields).
    async fn merge_tags(&self) -> Vec<MergeTag> {
        svc::merge_tags(&svc::custom_fields_of(&self.0))
            .into_iter()
            .map(|t| MergeTag {
                label: t.label,
                value: t.value,
                group: t.group,
                description: t.description,
                sample: t.sample,
            })
            .collect()
    }

    /// Most recent import job for this list, if any (running or finished).
    async fn latest_import(&self, ctx: &Context<'_>) -> Result<Option<ImportJob>> {
        Ok(subs_svc::latest_import(actor(ctx)?, self.0.id)?.map(ImportJob))
    }

    // ── Fields contributed by other domains (e.g. autoresponders) go below
    // ── this line. ───────────────────────────────────────────────────────────

    /// Liquid tag presets for the editor: built-ins plus this list's custom
    /// fields and segments.
    async fn personalization(
        &self,
        ctx: &Context<'_>,
    ) -> Result<super::personalization::Personalization> {
        super::personalization::for_list(ctx, self.0.id).await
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
        let list_id = self.0.id;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(
                crate::services::autoresponders::list_for_list(db, actor, list_id, page)
                    .await?
                    .map(super::autoresponders::Autoresponder),
            )
        })
        .await
    }
}

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CreateListInput {
    pub name: String,
    pub double_opt_in: Option<bool>,
}

#[derive(InputObject)]
pub struct ListEmailSettingsInput {
    pub enabled: bool,
    pub subject: Option<String>,
    pub body: Option<String>,
}

impl From<ListEmailSettingsInput> for svc::ListEmailSettings {
    fn from(i: ListEmailSettingsInput) -> Self {
        Self {
            enabled: i.enabled,
            subject: i.subject,
            body: i.body,
        }
    }
}

#[derive(InputObject)]
pub struct UpdateListInput {
    pub name: String,
    pub double_opt_in: bool,
    pub subscribed_url: Option<String>,
    pub confirm_url: Option<String>,
    pub already_subscribed_url: Option<String>,
    pub unsubscribed_url: Option<String>,
    pub no_consent_url: Option<String>,
    pub reconsent_success_url: Option<String>,
    pub confirmation_email: ListEmailSettingsInput,
    pub thank_you_email: ListEmailSettingsInput,
    pub goodbye_email: ListEmailSettingsInput,
    pub unsubscribe_from_all_lists: bool,
    pub unsubscribe_confirm: bool,
    pub gdpr_enabled: bool,
    pub marketing_permission: Option<String>,
    pub what_to_expect: Option<String>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum HousekeepingAction {
    /// Delete unsubscribed/bounced/complained subscribers inactive for `days`.
    PurgeInactive,
    /// Delete unconfirmed subscribers older than `days`.
    PurgeUnconfirmed,
    /// Delete subscribers who opened none of the last campaigns within `days`.
    PurgeNoOpens,
    /// Delete subscribers who clicked none of the last campaigns within `days`.
    PurgeNoClicks,
    /// Remove duplicate emails within the list.
    Dedupe,
}

impl From<HousekeepingAction> for housekeeping::Action {
    fn from(a: HousekeepingAction) -> Self {
        match a {
            HousekeepingAction::PurgeInactive => Self::PurgeInactive,
            HousekeepingAction::PurgeUnconfirmed => Self::PurgeUnconfirmed,
            HousekeepingAction::PurgeNoOpens => Self::PurgeNoOpens,
            HousekeepingAction::PurgeNoClicks => Self::PurgeNoClicks,
            HousekeepingAction::Dedupe => Self::Dedupe,
        }
    }
}

// ── Query ────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct ListsQuery;

#[Object]
impl ListsQuery {
    async fn list(&self, ctx: &Context<'_>, id: OpaqueId<ListTag>) -> Result<Option<List>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(l) => Ok(Some(List(l))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

// ── Mutation ─────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct ListsMutation;

#[Object]
impl ListsMutation {
    async fn create_list(
        &self,
        ctx: &Context<'_>,
        brand_id: OpaqueId<BrandTag>,
        input: CreateListInput,
    ) -> Result<List> {
        Ok(List(
            svc::create(
                db(ctx),
                actor(ctx)?,
                brand_id.raw(),
                &input.name,
                input.double_opt_in,
            )
            .await?,
        ))
    }

    async fn update_list(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ListTag>,
        input: UpdateListInput,
    ) -> Result<List> {
        let update = svc::ListUpdate {
            name: input.name,
            double_opt_in: input.double_opt_in,
            subscribed_url: input.subscribed_url,
            confirm_url: input.confirm_url,
            already_subscribed_url: input.already_subscribed_url,
            unsubscribed_url: input.unsubscribed_url,
            no_consent_url: input.no_consent_url,
            reconsent_success_url: input.reconsent_success_url,
            confirmation_email: input.confirmation_email.into(),
            thank_you_email: input.thank_you_email.into(),
            goodbye_email: input.goodbye_email.into(),
            unsubscribe_from_all_lists: input.unsubscribe_from_all_lists,
            unsubscribe_confirm: input.unsubscribe_confirm,
            gdpr_enabled: input.gdpr_enabled,
            marketing_permission: input.marketing_permission,
            what_to_expect: input.what_to_expect,
        };
        Ok(List(
            svc::update(db(ctx), actor(ctx)?, id.raw(), update).await?,
        ))
    }

    async fn delete_list(&self, ctx: &Context<'_>, id: OpaqueId<ListTag>) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }

    async fn set_list_hidden(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ListTag>,
        hidden: bool,
    ) -> Result<List> {
        Ok(List(
            svc::set_hidden(db(ctx), actor(ctx)?, id.raw(), hidden).await?,
        ))
    }

    async fn add_custom_field(
        &self,
        ctx: &Context<'_>,
        list_id: OpaqueId<ListTag>,
        name: String,
        #[graphql(name = "type")] kind: CustomFieldType,
    ) -> Result<List> {
        Ok(List(
            svc::add_custom_field(db(ctx), actor(ctx)?, list_id.raw(), &name, kind.into()).await?,
        ))
    }

    async fn delete_custom_field(
        &self,
        ctx: &Context<'_>,
        list_id: OpaqueId<ListTag>,
        name: String,
    ) -> Result<List> {
        Ok(List(
            svc::delete_custom_field(db(ctx), actor(ctx)?, list_id.raw(), &name).await?,
        ))
    }

    async fn run_housekeeping(
        &self,
        ctx: &Context<'_>,
        list_id: OpaqueId<ListTag>,
        action: HousekeepingAction,
        days: Option<i32>,
    ) -> Result<BulkResult> {
        let n = housekeeping::run(db(ctx), actor(ctx)?, list_id.raw(), action.into(), days).await?;
        Ok(BulkResult {
            affected: clamp(n as i64),
        })
    }
}
