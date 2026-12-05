//! Subscribers and CSV imports: types, queries and mutations.

use async_graphql::{Context, Enum, InputObject, Object, Result, SimpleObject, Upload};

use super::brands::clamp;
use super::common::BulkResult;
use super::context::{actor, db};
use super::lists::{CustomFieldType, List};
use crate::database::entities::subscribers;
use crate::services::import_progress::{self, JobSnapshot};
use crate::services::lists::custom_fields_of;
use crate::services::subscribers as svc;
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{
    ImportJob as ImportJobTag, List as ListTag, OpaqueId, Subscriber as SubscriberTag,
};

// ── Enums ────────────────────────────────────────────────────────────────────

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SubscriberStatus {
    Subscribed,
    Unsubscribed,
    Unconfirmed,
    Bounced,
    SoftBounced,
    Complained,
}

impl From<svc::SubscriptionStatus> for SubscriberStatus {
    fn from(s: svc::SubscriptionStatus) -> Self {
        use svc::SubscriptionStatus as S;
        match s {
            S::Subscribed | S::NotInList => Self::Subscribed,
            S::Unsubscribed => Self::Unsubscribed,
            S::Unconfirmed => Self::Unconfirmed,
            S::Bounced => Self::Bounced,
            S::SoftBounced => Self::SoftBounced,
            S::Complained => Self::Complained,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SubscriberStatusFilter {
    All,
    Active,
    Unconfirmed,
    Unsubscribed,
    Bounced,
    Complained,
}

impl From<SubscriberStatusFilter> for svc::StatusFilter {
    fn from(f: SubscriberStatusFilter) -> Self {
        match f {
            SubscriberStatusFilter::All => Self::All,
            SubscriberStatusFilter::Active => Self::Active,
            SubscriberStatusFilter::Unconfirmed => Self::Unconfirmed,
            SubscriberStatusFilter::Unsubscribed => Self::Unsubscribed,
            SubscriberStatusFilter::Bounced => Self::Bounced,
            SubscriberStatusFilter::Complained => Self::Complained,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum SubscriberSource {
    App,
    Api,
    Import,
    Form,
    Unknown,
}

impl From<svc::Source> for SubscriberSource {
    fn from(s: svc::Source) -> Self {
        match s {
            svc::Source::App => Self::App,
            svc::Source::Api => Self::Api,
            svc::Source::Import => Self::Import,
            svc::Source::Form => Self::Form,
            svc::Source::Unknown => Self::Unknown,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum BulkSubscriberAction {
    Unsubscribe,
    Resubscribe,
    Delete,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ImportMode {
    /// Insert new rows, skip existing.
    Add,
    /// Update name/custom fields of existing rows.
    Update,
    /// Mark matching rows unsubscribed.
    Unsubscribe,
    /// Permanently delete matching rows.
    Delete,
}

impl From<ImportMode> for import_progress::ImportMode {
    fn from(m: ImportMode) -> Self {
        match m {
            ImportMode::Add => Self::Add,
            ImportMode::Update => Self::Update,
            ImportMode::Unsubscribe => Self::Unsubscribe,
            ImportMode::Delete => Self::Delete,
        }
    }
}

impl From<import_progress::ImportMode> for ImportMode {
    fn from(m: import_progress::ImportMode) -> Self {
        use import_progress::ImportMode as M;
        match m {
            M::Add => Self::Add,
            M::Update => Self::Update,
            M::Unsubscribe => Self::Unsubscribe,
            M::Delete => Self::Delete,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ImportStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl From<import_progress::ImportStatus> for ImportStatus {
    fn from(s: import_progress::ImportStatus) -> Self {
        use import_progress::ImportStatus as S;
        match s {
            S::Queued => Self::Queued,
            S::Running => Self::Running,
            S::Completed => Self::Completed,
            S::Failed => Self::Failed,
            S::Cancelled => Self::Cancelled,
        }
    }
}

// ── Subscriber ───────────────────────────────────────────────────────────────

#[derive(SimpleObject)]
pub struct CustomFieldValue {
    pub name: String,
    #[graphql(name = "type")]
    pub kind: CustomFieldType,
    /// Raw value; DATE fields are ISO dates (YYYY-MM-DD).
    pub value: Option<String>,
}

pub struct Subscriber(pub subscribers::Model);

fn ts(v: Option<i64>) -> Option<chrono::DateTime<chrono::Utc>> {
    v.filter(|t| *t > 0)
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
}

#[Object]
impl Subscriber {
    async fn id(&self) -> OpaqueId<SubscriberTag> {
        OpaqueId::new(self.0.id)
    }

    async fn email(&self) -> &str {
        self.0.email.as_deref().unwrap_or_default()
    }

    async fn name(&self) -> Option<&str> {
        self.0.name.as_deref()
    }

    async fn status(&self) -> SubscriberStatus {
        svc::status_of(&self.0).into()
    }

    async fn list(&self, ctx: &Context<'_>) -> Result<List> {
        let (_, l) = svc::get_with_list(db(ctx), actor(ctx)?, self.0.id).await?;
        Ok(List(l))
    }

    async fn custom_fields(&self, ctx: &Context<'_>) -> Result<Vec<CustomFieldValue>> {
        let (_, l) = svc::get_with_list(db(ctx), actor(ctx)?, self.0.id).await?;
        Ok(svc::custom_values(&self.0, &custom_fields_of(&l))
            .into_iter()
            .map(|(f, value)| CustomFieldValue {
                name: f.name,
                kind: f.kind.into(),
                value,
            })
            .collect())
    }

    async fn joined_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        ts(self.0.join_date)
    }

    async fn updated_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        ts(self.0.timestamp)
    }

    async fn ip(&self) -> Option<&str> {
        self.0.ip.as_deref()
    }

    async fn country(&self) -> Option<&str> {
        self.0.country.as_deref()
    }

    async fn referrer(&self) -> Option<&str> {
        self.0.referrer.as_deref()
    }

    async fn notes(&self) -> Option<&str> {
        self.0.notes.as_deref()
    }

    async fn gdpr_consent(&self) -> bool {
        self.0.gdpr == Some(1)
    }

    async fn source(&self) -> SubscriberSource {
        svc::Source::from_db(self.0.added_via).into()
    }

    async fn soft_bounce_count(&self) -> i32 {
        self.0.bounce_soft.unwrap_or(0)
    }
}

// ── Import job ───────────────────────────────────────────────────────────────

pub struct ImportJob(pub JobSnapshot);

#[Object]
impl ImportJob {
    async fn id(&self) -> OpaqueId<ImportJobTag> {
        OpaqueId::new(self.0.id)
    }

    async fn list(&self, ctx: &Context<'_>) -> Result<List> {
        Ok(List(
            crate::services::lists::get(db(ctx), actor(ctx)?, self.0.list_id).await?,
        ))
    }

    async fn mode(&self) -> ImportMode {
        self.0.mode.into()
    }

    async fn status(&self) -> ImportStatus {
        self.0.status.into()
    }

    async fn filename(&self) -> Option<&str> {
        self.0.filename.as_deref()
    }

    async fn total_rows(&self) -> Option<i32> {
        self.0.total_rows.map(clamp)
    }

    async fn processed_rows(&self) -> i32 {
        clamp(self.0.processed_rows)
    }

    async fn affected(&self) -> i32 {
        clamp(self.0.affected)
    }

    async fn skipped(&self) -> i32 {
        clamp(self.0.skipped)
    }

    async fn error(&self) -> Option<&str> {
        self.0.error.as_deref()
    }

    /// GET /files/imports/{jobId}/skipped.csv when skipped > 0.
    async fn skipped_rows_url(&self) -> Option<String> {
        (self.0.skipped > 0).then(|| {
            format!(
                "/files/imports/{}/skipped.csv",
                OpaqueId::<ImportJobTag>::new(self.0.id)
            )
        })
    }

    async fn started_at(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::from_timestamp(self.0.started_at, 0).unwrap_or_default()
    }

    async fn finished_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        ts(self.0.finished_at)
    }
}

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(InputObject)]
pub struct CustomFieldValueInput {
    pub name: String,
    pub value: Option<String>,
}

pub(crate) fn cf_pairs(v: Option<Vec<CustomFieldValueInput>>) -> Vec<(String, Option<String>)> {
    v.unwrap_or_default()
        .into_iter()
        .map(|c| (c.name, c.value))
        .collect()
}

#[derive(InputObject)]
pub struct AddSubscriberInput {
    pub email: String,
    pub name: Option<String>,
    pub custom_fields: Option<Vec<CustomFieldValueInput>>,
    pub notes: Option<String>,
    pub gdpr_consent: Option<bool>,
}

#[derive(InputObject)]
pub struct UpdateSubscriberInput {
    pub email: String,
    pub name: Option<String>,
    pub custom_fields: Option<Vec<CustomFieldValueInput>>,
    pub notes: Option<String>,
}

#[derive(InputObject)]
pub struct StartImportInput {
    pub list_id: OpaqueId<ListTag>,
    pub file: Upload,
    pub mode: ImportMode,
    /// First row is a header (email,name,custom...).
    #[graphql(default_with = "Some(true)")]
    pub has_header: Option<bool>,
}

// ── Query ────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct SubscribersQuery;

#[Object]
impl SubscribersQuery {
    async fn subscriber(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SubscriberTag>,
    ) -> Result<Option<Subscriber>> {
        match svc::get(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(s) => Ok(Some(Subscriber(s))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    async fn import_job(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ImportJobTag>,
    ) -> Result<Option<ImportJob>> {
        match svc::import_job(db(ctx), actor(ctx)?, id.raw()).await {
            Ok(j) => Ok(Some(ImportJob(j))),
            Err(AppError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

// ── Mutation ─────────────────────────────────────────────────────────────────

#[derive(Default)]
pub struct SubscribersMutation;

#[Object]
impl SubscribersMutation {
    async fn add_subscriber(
        &self,
        ctx: &Context<'_>,
        list_id: OpaqueId<ListTag>,
        input: AddSubscriberInput,
    ) -> Result<Subscriber> {
        Ok(Subscriber(
            svc::add(
                db(ctx),
                actor(ctx)?,
                list_id.raw(),
                svc::AddSubscriber {
                    email: input.email,
                    name: input.name,
                    custom_fields: cf_pairs(input.custom_fields),
                    notes: input.notes,
                    gdpr_consent: input.gdpr_consent,
                },
            )
            .await?,
        ))
    }

    async fn update_subscriber(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SubscriberTag>,
        input: UpdateSubscriberInput,
    ) -> Result<Subscriber> {
        let custom_fields = input.custom_fields.map(|v| cf_pairs(Some(v)));
        Ok(Subscriber(
            svc::update(
                db(ctx),
                actor(ctx)?,
                id.raw(),
                svc::UpdateSubscriber {
                    email: input.email,
                    name: input.name,
                    custom_fields,
                    notes: input.notes,
                },
            )
            .await?,
        ))
    }

    async fn unsubscribe_subscriber(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SubscriberTag>,
    ) -> Result<Subscriber> {
        Ok(Subscriber(
            svc::set_unsubscribed(db(ctx), actor(ctx)?, id.raw(), true).await?,
        ))
    }

    async fn resubscribe_subscriber(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SubscriberTag>,
    ) -> Result<Subscriber> {
        Ok(Subscriber(
            svc::set_unsubscribed(db(ctx), actor(ctx)?, id.raw(), false).await?,
        ))
    }

    async fn delete_subscriber(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<SubscriberTag>,
    ) -> Result<bool> {
        svc::delete(db(ctx), actor(ctx)?, id.raw()).await?;
        Ok(true)
    }

    async fn bulk_subscribers(
        &self,
        ctx: &Context<'_>,
        list_id: OpaqueId<ListTag>,
        ids: Vec<OpaqueId<SubscriberTag>>,
        action: BulkSubscriberAction,
    ) -> Result<BulkResult> {
        let ids: Vec<i32> = ids.iter().map(|i| i.raw()).collect();
        let action = match action {
            BulkSubscriberAction::Unsubscribe => svc::BulkAction::Unsubscribe,
            BulkSubscriberAction::Resubscribe => svc::BulkAction::Resubscribe,
            BulkSubscriberAction::Delete => svc::BulkAction::Delete,
        };
        let n = svc::bulk(db(ctx), actor(ctx)?, list_id.raw(), &ids, action).await?;
        Ok(BulkResult {
            affected: clamp(n as i64),
        })
    }

    async fn start_subscriber_import(
        &self,
        ctx: &Context<'_>,
        input: StartImportInput,
    ) -> Result<ImportJob> {
        let (filename, bytes) = super::upload::read(ctx, &input.file, "file")?;
        Ok(ImportJob(
            svc::start_import(
                db(ctx),
                actor(ctx)?,
                input.list_id.raw(),
                Some(filename).filter(|f| !f.is_empty()),
                bytes,
                input.mode.into(),
                input.has_header.unwrap_or(true),
            )
            .await?,
        ))
    }

    async fn cancel_import(
        &self,
        ctx: &Context<'_>,
        id: OpaqueId<ImportJobTag>,
    ) -> Result<ImportJob> {
        Ok(ImportJob(
            svc::cancel_import(db(ctx), actor(ctx)?, id.raw()).await?,
        ))
    }
}
