//! Subscribers: search/filter/paginate, add/edit, unsubscribe/resubscribe,
//! delete, bulk actions, CSV export and asynchronous CSV import.
//!
//! Operations reachable from GraphQL/MCP take the calling [`Actor`] and check
//! `lists:*` scopes plus list ownership through [`authz`]. The internal
//! helpers at the bottom (`subscribe`, `unsubscribe`, `mark_bounced`, …) run
//! without an actor: they are used by the public subscription flow (after
//! token validation) and by bounce/complaint webhooks.

use std::collections::{HashMap, HashSet};

use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait,
    DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
    TransactionTrait,
};

use crate::auth::{Actor, Scope};
use crate::database::entities::{
    blocked_domains, lists, subscribers, subscribers_seg, suppression_list,
};
use crate::services::authz;
use crate::services::import_progress::{self, ImportJob, ImportMode, ImportStatus, JobSnapshot};
use crate::services::lists::{
    CustomField, custom_fields_of, display_value, merge_values, normalize_value, pack_values,
    unpack_values,
};
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

// ── Status & source ──────────────────────────────────────────────────────────

/// Typed subscription status for an email/list pair.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    Subscribed,
    Unsubscribed,
    Unconfirmed,
    Bounced,
    Complained,
    SoftBounced,
    NotInList,
}

/// Status of a subscriber row. Terminal states win over confirmation.
pub fn status_of(s: &subscribers::Model) -> SubscriptionStatus {
    if s.complaint.unwrap_or(0) == 1 {
        SubscriptionStatus::Complained
    } else if s.bounced.unwrap_or(0) == 1 {
        SubscriptionStatus::Bounced
    } else if s.unsubscribed.unwrap_or(0) == 1 {
        SubscriptionStatus::Unsubscribed
    } else if s.confirmed.unwrap_or(0) != 1 {
        SubscriptionStatus::Unconfirmed
    } else if s.bounce_soft.unwrap_or(0) > 0 {
        SubscriptionStatus::SoftBounced
    } else {
        SubscriptionStatus::Subscribed
    }
}

/// How a subscriber was added (`subscribers.added_via`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    App,
    Api,
    Form,
    Import,
    Unknown,
}

impl Source {
    pub fn as_db(self) -> i16 {
        match self {
            Self::App => 1,
            Self::Api => 2,
            Self::Form => 3,
            Self::Import => 4,
            Self::Unknown => 0,
        }
    }

    pub fn from_db(v: Option<i16>) -> Self {
        match v {
            Some(1) => Self::App,
            Some(2) => Self::Api,
            Some(3) => Self::Form,
            Some(4) => Self::Import,
            _ => Self::Unknown,
        }
    }
}

/// Status filter for subscriber listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusFilter {
    #[default]
    All,
    Active,
    Unconfirmed,
    Unsubscribed,
    Bounced,
    Complained,
}

impl StatusFilter {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "active" | "subscribed" => Self::Active,
            "unconfirmed" => Self::Unconfirmed,
            "unsubscribed" => Self::Unsubscribed,
            "bounced" => Self::Bounced,
            "complained" | "spam" => Self::Complained,
            _ => Self::All,
        }
    }

    fn condition(self) -> Condition {
        use subscribers::Column as S;
        let not_terminal = || {
            Condition::all()
                .add(S::Unsubscribed.eq(0i16))
                .add(S::Bounced.eq(0i16))
                .add(S::Complaint.eq(0i16))
        };
        match self {
            Self::All => Condition::all(),
            Self::Active => not_terminal().add(S::Confirmed.eq(1i16)),
            Self::Unconfirmed => not_terminal().add(
                Condition::any()
                    .add(S::Confirmed.ne(1i16))
                    .add(S::Confirmed.is_null()),
            ),
            Self::Unsubscribed => Condition::all().add(S::Unsubscribed.eq(1i16)),
            Self::Bounced => Condition::all().add(S::Bounced.eq(1i16)),
            Self::Complained => Condition::all().add(S::Complaint.eq(1i16)),
        }
    }
}

/// Custom-field values of a subscriber for API output (DATE as ISO dates).
pub fn custom_values(
    s: &subscribers::Model,
    fields: &[CustomField],
) -> Vec<(CustomField, Option<String>)> {
    let raw = unpack_values(s.custom_fields.as_deref(), fields);
    fields
        .iter()
        .cloned()
        .zip(raw)
        .map(|(f, v)| {
            let shown = display_value(f.kind, &v);
            (f, shown)
        })
        .collect()
}

// ── Queries ──────────────────────────────────────────────────────────────────

/// Subscribers of a list, newest first.
pub async fn list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    status: StatusFilter,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<subscribers::Model>> {
    actor.require(Scope::SubscribersRead)?;
    authz::list(db, actor, list_id).await?;
    let mut select = subscribers::Entity::find()
        .filter(subscribers::Column::List.eq(list_id))
        .filter(status.condition())
        .order_by_desc(subscribers::Column::Id);
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        use sea_orm::sea_query::extension::postgres::PgExpr;
        let pat = crate::services::lists::like_contains(q);
        select = select.filter(
            Condition::any()
                .add(Expr::col((subscribers::Entity, subscribers::Column::Email)).ilike(&pat))
                .add(Expr::col((subscribers::Entity, subscribers::Column::Name)).ilike(&pat)),
        );
    }
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<subscribers::Model> {
    actor.require(Scope::SubscribersRead)?;
    Ok(authz::subscriber(db, actor, id).await?.0)
}

/// Subscriber + its list.
pub async fn get_with_list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<(subscribers::Model, lists::Model)> {
    actor.require(Scope::SubscribersRead)?;
    authz::subscriber(db, actor, id).await
}

/// Status of `email` on a list (MCP `get_subscriber_status`).
pub async fn status_by_email<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    email: &str,
) -> AppResult<SubscriptionStatus> {
    actor.require(Scope::SubscribersRead)?;
    authz::list(db, actor, list_id).await?;
    get_status(db, email, list_id).await
}

/// Number of active subscribers on a list.
pub async fn count_active<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
) -> AppResult<i64> {
    actor.require(Scope::SubscribersRead)?;
    authz::list(db, actor, list_id).await?;
    active_count(db, list_id).await
}

// ── Single-row mutations ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct AddSubscriber {
    pub email: String,
    pub name: Option<String>,
    pub custom_fields: Vec<(String, Option<String>)>,
    pub notes: Option<String>,
    pub gdpr_consent: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateSubscriber {
    pub email: String,
    pub name: Option<String>,
    /// `None` leaves custom fields unchanged.
    pub custom_fields: Option<Vec<(String, Option<String>)>>,
    pub notes: Option<String>,
}

fn normalize_email(email: &str) -> AppResult<String> {
    let e = email.trim().to_lowercase();
    if !is_valid_email(&e) {
        return Err(AppError::validation("email", "Enter a valid email address"));
    }
    Ok(e)
}

fn nonempty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

async fn email_taken<C: ConnectionTrait>(
    db: &C,
    list_id: i32,
    email: &str,
    except: Option<i32>,
) -> AppResult<bool> {
    let mut q = subscribers::Entity::find()
        .filter(subscribers::Column::List.eq(list_id))
        .filter(Expr::col((subscribers::Entity, subscribers::Column::Email)).eq(email));
    if let Some(id) = except {
        q = q.filter(subscribers::Column::Id.ne(id));
    }
    Ok(q.count(db).await? > 0)
}

/// Add a confirmed subscriber by hand (no opt-in email).
pub async fn add(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    input: AddSubscriber,
) -> AppResult<subscribers::Model> {
    actor.require(Scope::SubscribersWrite)?;
    let list = authz::list(db, actor, list_id).await?;
    let email = normalize_email(&input.email)?;
    if email_taken(db, list_id, &email, None).await? {
        return Err(AppError::validation(
            "email",
            "This email is already on the list",
        ));
    }
    let fields = custom_fields_of(&list);
    let packed = merge_values(&fields, None, &input.custom_fields)?;
    let now = chrono::Utc::now().timestamp();
    let row = subscribers::ActiveModel {
        user_id: Set(list.user_id),
        email: Set(Some(email)),
        name: Set(nonempty(input.name)),
        list: Set(Some(list_id)),
        custom_fields: Set(Some(packed)),
        unsubscribed: Set(Some(0)),
        bounced: Set(Some(0)),
        bounce_soft: Set(Some(0)),
        complaint: Set(Some(0)),
        confirmed: Set(Some(1)),
        timestamp: Set(Some(now)),
        join_date: Set(Some(now)),
        method: Set(Some(1)),
        added_via: Set(Some(Source::App.as_db())),
        notes: Set(nonempty(input.notes)),
        gdpr: Set(Some(input.gdpr_consent.unwrap_or(false) as i16)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let _ = crate::services::rules::dispatch_subscriber_event(db, "subscribe", &row).await;
    Ok(row)
}

pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: UpdateSubscriber,
) -> AppResult<subscribers::Model> {
    actor.require(Scope::SubscribersWrite)?;
    let (row, list) = authz::subscriber(db, actor, id).await?;
    let email = normalize_email(&input.email)?;
    if email_taken(db, list.id, &email, Some(id)).await? {
        return Err(AppError::validation(
            "email",
            "Another subscriber on this list has that email",
        ));
    }
    let packed = match &input.custom_fields {
        Some(updates) => Some(merge_values(
            &custom_fields_of(&list),
            row.custom_fields.as_deref(),
            updates,
        )?),
        None => None,
    };
    let mut a: subscribers::ActiveModel = row.into();
    a.email = Set(Some(email));
    a.name = Set(nonempty(input.name));
    a.notes = Set(nonempty(input.notes));
    if let Some(p) = packed {
        a.custom_fields = Set(Some(p));
    }
    a.timestamp = Set(Some(chrono::Utc::now().timestamp()));
    Ok(a.update(db).await?)
}

/// Unsubscribe (`true`) or resubscribe (`false`) one subscriber.
pub async fn set_unsubscribed(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    unsubscribed: bool,
) -> AppResult<subscribers::Model> {
    actor.require(Scope::SubscribersWrite)?;
    let (row, _) = authz::subscriber(db, actor, id).await?;
    if !unsubscribed && (row.bounced == Some(1) || row.complaint == Some(1)) {
        return Err(AppError::Conflict(
            "Bounced or complained subscribers can't be resubscribed".into(),
        ));
    }
    let mut a: subscribers::ActiveModel = row.into();
    a.unsubscribed = Set(Some(unsubscribed as i16));
    if !unsubscribed {
        a.confirmed = Set(Some(1));
    }
    a.timestamp = Set(Some(chrono::Utc::now().timestamp()));
    let updated = a.update(db).await?;
    let event = if unsubscribed {
        "unsubscribe"
    } else {
        "subscribe"
    };
    let _ = crate::services::rules::dispatch_subscriber_event(db, event, &updated).await;
    Ok(updated)
}

pub async fn delete(db: &DatabaseConnection, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::SubscribersWrite)?;
    authz::subscriber(db, actor, id).await?;
    let txn = db.begin().await?;
    delete_ids(&txn, &[id]).await?;
    txn.commit().await?;
    Ok(())
}

async fn delete_ids<C: ConnectionTrait>(db: &C, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Ok(0);
    }
    subscribers_seg::Entity::delete_many()
        .filter(subscribers_seg::Column::SubscriberId.is_in(ids.iter().copied()))
        .exec(db)
        .await?;
    Ok(subscribers::Entity::delete_many()
        .filter(subscribers::Column::Id.is_in(ids.iter().copied()))
        .exec(db)
        .await?
        .rows_affected)
}

// ── Bulk ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkAction {
    Unsubscribe,
    Resubscribe,
    Delete,
}

/// Apply `action` to `ids` on `list_id`. Ids from other lists are ignored.
pub async fn bulk(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    ids: &[i32],
    action: BulkAction,
) -> AppResult<u64> {
    actor.require(Scope::SubscribersWrite)?;
    authz::list(db, actor, list_id).await?;
    if ids.is_empty() {
        return Ok(0);
    }
    if ids.len() > 10_000 {
        return Err(AppError::validation(
            "ids",
            "Select at most 10,000 subscribers",
        ));
    }
    let in_list = || {
        Condition::all()
            .add(subscribers::Column::List.eq(list_id))
            .add(subscribers::Column::Id.is_in(ids.iter().copied()))
    };
    let now = chrono::Utc::now().timestamp();
    let txn = db.begin().await?;
    let n = match action {
        BulkAction::Unsubscribe => {
            subscribers::Entity::update_many()
                .col_expr(subscribers::Column::Unsubscribed, Expr::value(1i16))
                .col_expr(subscribers::Column::Timestamp, Expr::value(now))
                .filter(in_list())
                .exec(&txn)
                .await?
                .rows_affected
        }
        BulkAction::Resubscribe => {
            subscribers::Entity::update_many()
                .col_expr(subscribers::Column::Unsubscribed, Expr::value(0i16))
                .col_expr(subscribers::Column::Confirmed, Expr::value(1i16))
                .col_expr(subscribers::Column::Timestamp, Expr::value(now))
                .filter(in_list())
                .filter(subscribers::Column::Bounced.ne(1i16))
                .filter(subscribers::Column::Complaint.ne(1i16))
                .exec(&txn)
                .await?
                .rows_affected
        }
        BulkAction::Delete => {
            let found: Vec<i32> = subscribers::Entity::find()
                .select_only()
                .column(subscribers::Column::Id)
                .filter(in_list())
                .into_tuple()
                .all(&txn)
                .await?;
            delete_ids(&txn, &found).await?
        }
    };
    txn.commit().await?;
    Ok(n)
}

// ── API-style operations by email (MCP) ──────────────────────────────────────

/// Subscribe `email` through the API (honours the list's opt-in setting
/// unless `silent`).
pub async fn api_subscribe(
    db: &DatabaseConnection,
    actor: &Actor,
    app_url: &str,
    mut params: SubscribeParams,
) -> AppResult<SubscribeOutcome> {
    actor.require(Scope::SubscribersWrite)?;
    authz::list(db, actor, params.list_id).await?;
    if !is_valid_email(&params.email) {
        return Err(AppError::validation("email", "Enter a valid email address"));
    }
    params.source = Source::Api;
    params.app_url = app_url.to_string();
    subscribe(db, params).await
}

pub async fn api_unsubscribe(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    email: &str,
) -> AppResult<()> {
    actor.require(Scope::SubscribersWrite)?;
    authz::list(db, actor, list_id).await?;
    unsubscribe(db, email, list_id).await
}

pub async fn api_delete_by_email(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    email: &str,
) -> AppResult<u64> {
    actor.require(Scope::SubscribersWrite)?;
    authz::list(db, actor, list_id).await?;
    let email = email.trim().to_lowercase();
    let ids: Vec<i32> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .filter(subscribers::Column::List.eq(list_id))
        .filter(subscribers::Column::Email.eq(&email))
        .into_tuple()
        .all(db)
        .await?;
    if ids.is_empty() {
        return Err(AppError::NotFound("subscriber".into()));
    }
    let txn = db.begin().await?;
    let n = delete_ids(&txn, &ids).await?;
    txn.commit().await?;
    Ok(n)
}

// ── CSV export ───────────────────────────────────────────────────────────────

fn status_label(s: SubscriptionStatus) -> &'static str {
    match s {
        SubscriptionStatus::Subscribed => "subscribed",
        SubscriptionStatus::Unsubscribed => "unsubscribed",
        SubscriptionStatus::Unconfirmed => "unconfirmed",
        SubscriptionStatus::Bounced => "bounced",
        SubscriptionStatus::Complained => "complained",
        SubscriptionStatus::SoftBounced => "soft_bounced",
        SubscriptionStatus::NotInList => "not_in_list",
    }
}

/// CSV of `rows` with the list's custom fields as extra columns.
pub fn rows_to_csv(rows: &[subscribers::Model], fields: &[CustomField]) -> AppResult<Vec<u8>> {
    let mut w = crate::utils::csv::SafeWriter::new();
    let mut header: Vec<String> = ["email", "name", "status", "country", "joined", "gdpr"]
        .into_iter()
        .map(String::from)
        .collect();
    header.extend(fields.iter().map(|f| f.name.clone()));
    w.record(&header)?;
    for s in rows {
        let joined = s
            .join_date
            .or(s.timestamp)
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
            .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        let mut rec = vec![
            s.email.clone().unwrap_or_default(),
            s.name.clone().unwrap_or_default(),
            status_label(status_of(s)).to_string(),
            s.country.clone().unwrap_or_default(),
            joined,
            (s.gdpr.unwrap_or(0) == 1).to_string(),
        ];
        for (_, v) in custom_values(s, fields) {
            rec.push(v.unwrap_or_default());
        }
        w.record(&rec)?;
    }
    w.finish()
}

pub use crate::utils::csv::csv_safe;

/// Every subscriber of a list as CSV.
pub async fn export_csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
) -> AppResult<(lists::Model, Vec<u8>)> {
    actor.require(Scope::SubscribersRead)?;
    let list = authz::list(db, actor, list_id).await?;
    let rows = subscribers::Entity::find()
        .filter(subscribers::Column::List.eq(list_id))
        .order_by_asc(subscribers::Column::Id)
        .all(db)
        .await?;
    let csv = rows_to_csv(&rows, &custom_fields_of(&list))?;
    Ok((list, csv))
}

// ── CSV import ───────────────────────────────────────────────────────────────

/// One parsed CSV row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    pub email: String,
    pub name: Option<String>,
    /// `(field index, stored value)`; only non-empty cells.
    pub custom: Vec<(usize, String)>,
    /// Set when the row can't be imported.
    pub error: Option<String>,
}

/// Parse an uploaded CSV. With a header, columns are matched by name
/// (`email`, `name`, custom field names; case-insensitive); without one the
/// layout is `email,name,<custom fields in list order>`.
pub fn parse_import(
    bytes: &[u8],
    has_header: bool,
    fields: &[CustomField],
) -> AppResult<Vec<ImportRow>> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let mut records = rdr.records();

    let (email_col, name_col, cf_cols): (usize, Option<usize>, Vec<(usize, usize)>) = if has_header
    {
        let header = match records.next() {
            Some(Ok(h)) => h,
            _ => return Err(AppError::validation("file", "The file is empty")),
        };
        let cols: Vec<String> = header
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();
        let email_col = cols
            .iter()
            .position(|c| matches!(c.as_str(), "email" | "e-mail" | "email address"))
            .ok_or_else(|| AppError::validation("file", "No 'email' column in the header"))?;
        let name_col = cols
            .iter()
            .position(|c| matches!(c.as_str(), "name" | "full name"));
        let cf_cols = fields
            .iter()
            .enumerate()
            .filter_map(|(fi, f)| {
                cols.iter()
                    .position(|c| c.eq_ignore_ascii_case(&f.name))
                    .map(|ci| (ci, fi))
            })
            .collect();
        (email_col, name_col, cf_cols)
    } else {
        (
            0,
            Some(1),
            (0..fields.len()).map(|fi| (fi + 2, fi)).collect(),
        )
    };

    let mut out = Vec::new();
    for rec in records {
        let Ok(rec) = rec else {
            out.push(ImportRow {
                email: String::new(),
                name: None,
                custom: Vec::new(),
                error: Some("Malformed CSV row".into()),
            });
            continue;
        };
        if rec.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let email = rec.get(email_col).unwrap_or("").trim().to_lowercase();
        let mut row = ImportRow {
            name: name_col
                .and_then(|c| rec.get(c))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            custom: Vec::new(),
            error: None,
            email,
        };
        if !is_valid_email(&row.email) {
            row.error = Some("Invalid email address".into());
        }
        for (ci, fi) in &cf_cols {
            let v = rec.get(*ci).unwrap_or("").trim();
            if v.is_empty() {
                continue;
            }
            match normalize_value(&fields[*fi].name, fields[*fi].kind, v) {
                Ok(v) => row.custom.push((*fi, v)),
                Err(_) if row.error.is_none() => {
                    row.error = Some(format!("Invalid value for {}", fields[*fi].name));
                }
                Err(_) => {}
            }
        }
        out.push(row);
    }
    Ok(out)
}

fn pack_row(fields: &[CustomField], existing: Option<&str>, custom: &[(usize, String)]) -> String {
    let mut values = unpack_values(existing, fields);
    for (i, v) in custom {
        values[*i] = v.clone();
    }
    pack_values(&values)
}

/// Validate and start an asynchronous CSV import into `list_id`.
pub async fn start_import(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    filename: Option<String>,
    bytes: Vec<u8>,
    mode: ImportMode,
    has_header: bool,
) -> AppResult<JobSnapshot> {
    actor.require(Scope::SubscribersWrite)?;
    let list = authz::list(db, actor, list_id).await?;
    if bytes.len() > 5 * 1024 * 1024 {
        return Err(AppError::validation(
            "file",
            "CSV files may be at most 5 MB",
        ));
    }
    if import_progress::running_for_list(list_id) {
        return Err(AppError::Conflict(
            "An import is already running for this list".into(),
        ));
    }
    let fields = custom_fields_of(&list);
    let rows = parse_import(&bytes, has_header, &fields)?;
    let job = import_progress::begin(list_id, mode, filename);
    job.set_running(rows.len() as i64);
    let snapshot = job.snapshot();
    let db = db.clone();
    tokio::spawn(async move {
        let result = run_import(&db, &job, &list, &fields, rows, mode).await;
        match result {
            Ok(()) if job.is_cancelled() => job.finish(ImportStatus::Cancelled, None),
            Ok(()) => job.finish(ImportStatus::Completed, None),
            Err(e) => {
                tracing::error!(error = %e, list_id, "CSV import failed");
                job.finish(ImportStatus::Failed, Some(e.public_message()));
            }
        }
    });
    Ok(snapshot)
}

const IMPORT_CHUNK: usize = 500;

async fn run_import(
    db: &DatabaseConnection,
    job: &ImportJob,
    list: &lists::Model,
    fields: &[CustomField],
    rows: Vec<ImportRow>,
    mode: ImportMode,
) -> AppResult<()> {
    let brand_id = list.app.unwrap_or_default();
    let blocked: HashSet<String> = if mode == ImportMode::Add {
        blocked_domains::Entity::find()
            .select_only()
            .column(blocked_domains::Column::Domain)
            .filter(blocked_domains::Column::App.eq(brand_id))
            .into_tuple::<Option<String>>()
            .all(db)
            .await?
            .into_iter()
            .flatten()
            .map(|d| d.to_ascii_lowercase())
            .collect()
    } else {
        HashSet::new()
    };
    let mut seen: HashSet<String> = HashSet::new();
    for chunk in rows.chunks(IMPORT_CHUNK) {
        if job.is_cancelled() {
            return Ok(());
        }
        let txn = db.begin().await?;
        import_chunk(&txn, job, list, fields, chunk, mode, &blocked, &mut seen).await?;
        txn.commit().await?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn import_chunk<C: ConnectionTrait>(
    db: &C,
    job: &ImportJob,
    list: &lists::Model,
    fields: &[CustomField],
    chunk: &[ImportRow],
    mode: ImportMode,
    blocked: &HashSet<String>,
    seen: &mut HashSet<String>,
) -> AppResult<()> {
    let brand_id = list.app.unwrap_or_default();
    let emails: Vec<String> = chunk
        .iter()
        .filter(|r| r.error.is_none())
        .map(|r| r.email.clone())
        .collect();
    let existing: HashMap<String, subscribers::Model> = if emails.is_empty() {
        HashMap::new()
    } else {
        subscribers::Entity::find()
            .filter(subscribers::Column::List.eq(list.id))
            .filter(subscribers::Column::Email.is_in(emails.clone()))
            .all(db)
            .await?
            .into_iter()
            .filter_map(|s| Some((s.email.clone()?.to_lowercase(), s)))
            .collect()
    };
    let (suppressed, bounced): (HashSet<String>, HashSet<String>) =
        if mode == ImportMode::Add && !emails.is_empty() {
            let sup = suppression_list::Entity::find()
                .select_only()
                .column(suppression_list::Column::Email)
                .filter(suppression_list::Column::App.eq(brand_id))
                .filter(suppression_list::Column::Email.is_in(emails.clone()))
                .into_tuple::<Option<String>>()
                .all(db)
                .await?
                .into_iter()
                .flatten()
                .map(|e| e.to_lowercase())
                .collect();
            let bnc = subscribers::Entity::find()
                .select_only()
                .column(subscribers::Column::Email)
                .filter(subscribers::Column::Bounced.eq(1i16))
                .filter(subscribers::Column::Email.is_in(emails.clone()))
                .into_tuple::<Option<String>>()
                .all(db)
                .await?
                .into_iter()
                .flatten()
                .map(|e| e.to_lowercase())
                .collect();
            (sup, bnc)
        } else {
            (HashSet::new(), HashSet::new())
        };

    let now = chrono::Utc::now().timestamp();
    let mut inserts = Vec::new();
    for row in chunk {
        if job.is_cancelled() {
            break;
        }
        if let Some(err) = &row.error {
            job.skip(&row.email, err);
            continue;
        }
        if !seen.insert(row.email.clone()) {
            job.skip(&row.email, "Duplicate row in file");
            continue;
        }
        let current = existing.get(&row.email);
        match mode {
            ImportMode::Add => {
                let domain = row.email.rsplit('@').next().unwrap_or("");
                if current.is_some() {
                    job.skip(&row.email, "Already on the list");
                } else if suppressed.contains(&row.email) {
                    job.skip(&row.email, "Suppressed");
                } else if blocked.contains(domain) {
                    job.skip(&row.email, "Blocked domain");
                } else if bounced.contains(&row.email) {
                    job.skip(&row.email, "Previously bounced");
                } else {
                    inserts.push(subscribers::ActiveModel {
                        user_id: Set(list.user_id),
                        email: Set(Some(row.email.clone())),
                        name: Set(row.name.clone()),
                        list: Set(Some(list.id)),
                        custom_fields: Set(Some(pack_row(fields, None, &row.custom))),
                        unsubscribed: Set(Some(0)),
                        bounced: Set(Some(0)),
                        bounce_soft: Set(Some(0)),
                        complaint: Set(Some(0)),
                        confirmed: Set(Some(1)),
                        timestamp: Set(Some(now)),
                        join_date: Set(Some(now)),
                        method: Set(Some(1)),
                        added_via: Set(Some(Source::Import.as_db())),
                        gdpr: Set(Some(0)),
                        ..Default::default()
                    });
                    job.row_done(true);
                }
            }
            ImportMode::Update => {
                let Some(cur) = current else {
                    job.skip(&row.email, "Not on the list");
                    continue;
                };
                let mut a: subscribers::ActiveModel = cur.clone().into();
                if let Some(n) = &row.name {
                    a.name = Set(Some(n.clone()));
                }
                a.custom_fields = Set(Some(pack_row(
                    fields,
                    cur.custom_fields.as_deref(),
                    &row.custom,
                )));
                a.timestamp = Set(Some(now));
                a.update(db).await?;
                job.row_done(true);
            }
            ImportMode::Unsubscribe => {
                let Some(cur) = current else {
                    job.skip(&row.email, "Not on the list");
                    continue;
                };
                subscribers::Entity::update_many()
                    .col_expr(subscribers::Column::Unsubscribed, Expr::value(1i16))
                    .col_expr(subscribers::Column::Timestamp, Expr::value(now))
                    .filter(subscribers::Column::Id.eq(cur.id))
                    .exec(db)
                    .await?;
                job.row_done(true);
            }
            ImportMode::Delete => {
                let Some(cur) = current else {
                    job.skip(&row.email, "Not on the list");
                    continue;
                };
                delete_ids(db, &[cur.id]).await?;
                job.row_done(true);
            }
        }
    }
    if !inserts.is_empty() {
        subscribers::Entity::insert_many(inserts).exec(db).await?;
    }
    Ok(())
}

/// Poll an import job.
pub async fn import_job<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    job_id: i32,
) -> AppResult<JobSnapshot> {
    actor.require(Scope::SubscribersRead)?;
    let job = import_progress::get(job_id).ok_or_else(|| AppError::not_found("import job"))?;
    let snap = job.snapshot();
    authz::list(db, actor, snap.list_id)
        .await
        .map_err(|_| AppError::not_found("import job"))?;
    Ok(snap)
}

/// Most recent import of a list (already authorized by the caller's list).
pub fn latest_import(actor: &Actor, list_id: i32) -> AppResult<Option<JobSnapshot>> {
    actor.require(Scope::SubscribersRead)?;
    Ok(import_progress::latest_for_list(list_id).map(|j| j.snapshot()))
}

pub async fn cancel_import<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    job_id: i32,
) -> AppResult<JobSnapshot> {
    actor.require(Scope::SubscribersWrite)?;
    let snap = import_job(db, actor, job_id).await?;
    if !snap.status.is_finished() {
        import_progress::cancel(job_id);
    }
    Ok(import_progress::get(job_id)
        .map(|j| j.snapshot())
        .unwrap_or(snap))
}

/// Skipped rows of an import as CSV (`email,reason`).
pub async fn skipped_csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    job_id: i32,
) -> AppResult<Vec<u8>> {
    import_job(db, actor, job_id).await?;
    let job = import_progress::get(job_id).ok_or_else(|| AppError::not_found("import job"))?;
    let mut w = crate::utils::csv::SafeWriter::new();
    w.record(["email", "reason"])?;
    for r in job.skipped_rows() {
        w.record([r.email.as_str(), r.reason.as_ref()])?;
    }
    w.finish()
}

// ═════════════════════════════════════════════════════════════════════════════
// Internal (actor-less) helpers: public subscription flow and webhooks.
// ═════════════════════════════════════════════════════════════════════════════

/// Parameters required to subscribe an email address to a mailing list.
#[derive(Debug, Clone)]
pub struct SubscribeParams {
    pub email: String,
    pub name: Option<String>,
    pub list_id: i32,
    pub ip: Option<String>,
    pub country: Option<String>,
    pub referrer: Option<String>,
    pub notes: Option<String>,
    pub gdpr: bool,
    /// Single opt-in regardless of the list's `opt_in` setting.
    pub silent: bool,
    /// Custom-field values (name → value).
    pub custom_fields: Vec<(String, Option<String>)>,
    pub source: Source,
    /// Public base URL for confirmation/unsubscribe links.
    pub app_url: String,
}

impl SubscribeParams {
    pub fn new(list_id: i32, email: impl Into<String>, app_url: impl Into<String>) -> Self {
        Self {
            email: email.into(),
            name: None,
            list_id,
            ip: None,
            country: None,
            referrer: None,
            notes: None,
            gdpr: false,
            silent: false,
            custom_fields: Vec::new(),
            source: Source::Api,
            app_url: app_url.into(),
        }
    }
}

/// Outcome of a `subscribe` call.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SubscribeOutcome {
    Subscribed,
    AlreadySubscribed,
    ConfirmationSent,
    Suppressed,
    Bounced,
    InvalidList,
    /// The person had unsubscribed from the list and gave no marketing
    /// consent, so they were not resubscribed (form submissions only).
    Unsubscribed,
}

/// Subscribe an email address to a list (no authorization: callers have
/// validated the list token or the actor). Sends the confirmation or
/// thank-you email and dispatches `subscribe` rules.
pub async fn subscribe(
    db: &DatabaseConnection,
    params: SubscribeParams,
) -> AppResult<SubscribeOutcome> {
    let SubscribeParams {
        email,
        name,
        list_id,
        ip,
        country,
        referrer,
        notes,
        gdpr,
        silent,
        custom_fields,
        source,
        app_url,
    } = params;

    let country = match (country, ip.as_deref()) {
        (Some(c), _) if !c.is_empty() => Some(c),
        (_, Some(ip)) => crate::services::geo::country_for_ip(ip),
        _ => None,
    };
    // Geolocate first, then persist only what `IP_STORAGE` allows.
    let ip = crate::utils::client_ip::store_ip(ip.as_deref());
    let email = email.trim().to_lowercase();

    let Some(list) = lists::Entity::find_by_id(list_id).one(db).await? else {
        return Ok(SubscribeOutcome::InvalidList);
    };
    let fields = custom_fields_of(&list);
    let app_id = list.app.unwrap_or_default();
    let opt_in = !silent && list.opt_in.unwrap_or(0) == 1;

    if is_email_bounced_globally(db, &email).await? {
        return Ok(SubscribeOutcome::Bounced);
    }

    let now = chrono::Utc::now().timestamp();
    let existing = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&email))
        .filter(subscribers::Column::List.eq(list_id))
        .one(db)
        .await?;

    if let Some(row) = existing {
        if row.complaint == Some(1) {
            return Ok(SubscribeOutcome::Suppressed);
        }
        let was_unsubscribed = row.unsubscribed.unwrap_or(0) == 1;
        let was_confirmed = row.confirmed.unwrap_or(0) == 1;
        if !was_unsubscribed && was_confirmed {
            return Ok(SubscribeOutcome::AlreadySubscribed);
        }
        let confirmed_after = if opt_in { 0i16 } else { 1 };
        let packed = merge_values(&fields, row.custom_fields.as_deref(), &custom_fields)
            .unwrap_or_else(|_| row.custom_fields.clone().unwrap_or_default());
        let mut active: subscribers::ActiveModel = row.into();
        active.unsubscribed = Set(Some(0));
        active.last_campaign = Set(None);
        active.timestamp = Set(Some(now));
        active.confirmed = Set(Some(confirmed_after));
        active.custom_fields = Set(Some(packed));
        if confirmed_after == 1 {
            active.join_date = Set(Some(now));
        }
        if let Some(n) = name {
            active.name = Set(Some(n));
        }
        active.gdpr = Set(Some(gdpr as i16));
        if let Some(v) = notes {
            active.notes = Set(Some(v));
        }
        if let Some(v) = ip {
            active.ip = Set(Some(v));
        }
        if let Some(v) = country {
            active.country = Set(Some(v));
        }
        if let Some(v) = referrer {
            active.referrer = Set(Some(v));
        }
        let updated = active.update(db).await?;
        return Ok(if opt_in {
            let _ = crate::services::list_emails::send_confirmation(db, &updated, &list, &app_url)
                .await;
            SubscribeOutcome::ConfirmationSent
        } else {
            let _ =
                crate::services::rules::dispatch_subscriber_event(db, "subscribe", &updated).await;
            let _ =
                crate::services::list_emails::send_thank_you(db, &updated, &list, &app_url).await;
            SubscribeOutcome::Subscribed
        });
    }

    if is_email_suppressed(db, app_id, &email).await? {
        return Ok(SubscribeOutcome::Suppressed);
    }

    let packed = merge_values(&fields, None, &custom_fields).unwrap_or_default();
    let inserted = subscribers::ActiveModel {
        user_id: Set(list.user_id),
        email: Set(Some(email.clone())),
        name: Set(name),
        list: Set(Some(list_id)),
        custom_fields: Set(Some(packed)),
        unsubscribed: Set(Some(0)),
        bounced: Set(Some(0)),
        bounce_soft: Set(Some(0)),
        complaint: Set(Some(0)),
        timestamp: Set(Some(now)),
        join_date: Set(if opt_in { None } else { Some(now) }),
        confirmed: Set(Some(if opt_in { 0 } else { 1 })),
        method: Set(Some(if opt_in { 2 } else { 1 })),
        added_via: Set(Some(source.as_db())),
        ip: Set(ip),
        country: Set(country),
        referrer: Set(referrer),
        gdpr: Set(Some(gdpr as i16)),
        notes: Set(notes),
        ..Default::default()
    }
    .insert(db)
    .await?;

    if opt_in {
        let _ =
            crate::services::list_emails::send_confirmation(db, &inserted, &list, &app_url).await;
        Ok(SubscribeOutcome::ConfirmationSent)
    } else {
        let _ = crate::services::rules::dispatch_subscriber_event(db, "subscribe", &inserted).await;
        let _ = crate::services::list_emails::send_thank_you(db, &inserted, &list, &app_url).await;
        Ok(SubscribeOutcome::Subscribed)
    }
}

/// Refresh a subscriber who submits a form again while already subscribed:
/// merge `custom_fields` into the stored values, set the name when given and
/// bump `timestamp`. Confirmation, consent and join date are left alone, and
/// no email or rule fires. `None` when the row no longer exists.
pub(crate) async fn update_from_form<C: ConnectionTrait>(
    db: &C,
    list_id: i32,
    email: &str,
    name: Option<String>,
    custom_fields: &[(String, Option<String>)],
) -> AppResult<Option<subscribers::Model>> {
    let email = email.trim().to_lowercase();
    let Some(list) = lists::Entity::find_by_id(list_id).one(db).await? else {
        return Ok(None);
    };
    let Some(row) = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&email))
        .filter(subscribers::Column::List.eq(list_id))
        .one(db)
        .await?
    else {
        return Ok(None);
    };
    let packed = merge_values(
        &custom_fields_of(&list),
        row.custom_fields.as_deref(),
        custom_fields,
    )?;
    let mut active: subscribers::ActiveModel = row.into();
    active.custom_fields = Set(Some(packed));
    if let Some(n) = name {
        active.name = Set(Some(n));
    }
    active.timestamp = Set(Some(chrono::Utc::now().timestamp()));
    Ok(Some(active.update(db).await?))
}

/// Mark a subscriber as unsubscribed on a specific list.
pub async fn unsubscribe(db: &DatabaseConnection, email: &str, list_id: i32) -> AppResult<()> {
    let email = email.trim().to_lowercase();
    let row = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&email))
        .filter(subscribers::Column::List.eq(list_id))
        .one(db)
        .await?
        .ok_or_else(|| AppError::NotFound("Subscriber not found".to_string()))?;
    unsubscribe_row(db, row, &public_url()).await
}

/// Unsubscribe one row, then fire rules and the goodbye email.
pub(crate) async fn unsubscribe_row(
    db: &DatabaseConnection,
    row: subscribers::Model,
    app_url: &str,
) -> AppResult<()> {
    let already = row.unsubscribed == Some(1);
    let list_id = row.list.unwrap_or_default();
    let mut active: subscribers::ActiveModel = row.into();
    active.unsubscribed = Set(Some(1));
    active.timestamp = Set(Some(chrono::Utc::now().timestamp()));
    let updated = active.update(db).await?;
    if already {
        return Ok(());
    }
    let _ = crate::services::rules::dispatch_subscriber_event(db, "unsubscribe", &updated).await;
    if let Some(list_row) = lists::Entity::find_by_id(list_id).one(db).await? {
        let _ = crate::services::list_emails::send_goodbye(db, &updated, &list_row, app_url).await;
    }
    Ok(())
}

fn public_url() -> String {
    std::env::var("FRONTEND_URL")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("APP_URL").ok())
        .unwrap_or_else(|| "http://localhost:3000".into())
}

/// Unsubscribe `email` from every list owned by the same brand.
pub async fn unsubscribe_all_in_brand<C: ConnectionTrait>(
    db: &C,
    email: &str,
    list_id: i32,
) -> AppResult<u64> {
    let email = email.trim().to_lowercase();
    let now = chrono::Utc::now().timestamp();
    let Some(list) = lists::Entity::find_by_id(list_id).one(db).await? else {
        return Ok(0);
    };
    let Some(app_id) = list.app else { return Ok(0) };
    let list_ids: Vec<i32> = lists::Entity::find()
        .select_only()
        .column(lists::Column::Id)
        .filter(lists::Column::App.eq(app_id))
        .into_tuple()
        .all(db)
        .await?;
    let result = subscribers::Entity::update_many()
        .col_expr(subscribers::Column::Unsubscribed, Expr::value(1i16))
        .col_expr(subscribers::Column::Timestamp, Expr::value(now))
        .filter(subscribers::Column::Email.eq(&email))
        .filter(subscribers::Column::List.is_in(list_ids))
        .exec(db)
        .await?;
    Ok(result.rows_affected)
}

/// Confirm a subscription (double opt-in). Returns `true` if the row is now
/// confirmed (also when it already was), `false` for unknown/mismatched ids.
pub async fn confirm_subscription(
    db: &DatabaseConnection,
    subscriber_id: i32,
    list_id: i32,
    app_url: &str,
) -> AppResult<bool> {
    let Some(row) = subscribers::Entity::find_by_id(subscriber_id)
        .one(db)
        .await?
    else {
        return Ok(false);
    };
    if row.list != Some(list_id) {
        return Ok(false);
    }
    if row.confirmed.unwrap_or(0) == 1 {
        return Ok(true);
    }
    let now = chrono::Utc::now().timestamp();
    let mut active: subscribers::ActiveModel = row.into();
    active.confirmed = Set(Some(1));
    active.timestamp = Set(Some(now));
    active.join_date = Set(Some(now));
    let updated = active.update(db).await?;
    let _ = crate::services::rules::dispatch_subscriber_event(db, "subscribe", &updated).await;
    if let Some(list_row) = lists::Entity::find_by_id(list_id).one(db).await? {
        let _ =
            crate::services::list_emails::send_thank_you(db, &updated, &list_row, app_url).await;
    }
    Ok(true)
}

/// Mark every subscriber row matching `email` as hard-bounced.
pub async fn mark_bounced<C: ConnectionTrait>(db: &C, email: &str) -> AppResult<u64> {
    let email = email.trim().to_lowercase();
    let now = chrono::Utc::now().timestamp();
    let result = subscribers::Entity::update_many()
        .col_expr(subscribers::Column::Bounced, Expr::value(1i16))
        .col_expr(subscribers::Column::Timestamp, Expr::value(now))
        .filter(subscribers::Column::Email.eq(&email))
        .exec(db)
        .await?;
    Ok(result.rows_affected)
}

/// Increment `bounce_soft` for every row matching `email`; promote to a hard
/// bounce once the counter reaches `hard_bounce_threshold`.
pub async fn record_soft_bounce<C: ConnectionTrait>(
    db: &C,
    email: &str,
    hard_bounce_threshold: i32,
) -> AppResult<()> {
    let email = email.trim().to_lowercase();
    subscribers::Entity::update_many()
        .col_expr(
            subscribers::Column::BounceSoft,
            Expr::col(subscribers::Column::BounceSoft).add(1),
        )
        .filter(subscribers::Column::Email.eq(&email))
        .exec(db)
        .await?;
    let highest_soft = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&email))
        .order_by_desc(subscribers::Column::BounceSoft)
        .one(db)
        .await?
        .and_then(|s| s.bounce_soft)
        .unwrap_or(0);
    if highest_soft >= hard_bounce_threshold {
        mark_bounced(db, &email).await?;
    }
    Ok(())
}

/// Mark every subscriber row matching `email` as a complaint.
pub async fn mark_complaint<C: ConnectionTrait>(db: &C, email: &str) -> AppResult<u64> {
    let email = email.trim().to_lowercase();
    let now = chrono::Utc::now().timestamp();
    let result = subscribers::Entity::update_many()
        .col_expr(subscribers::Column::Complaint, Expr::value(1i16))
        .col_expr(subscribers::Column::Unsubscribed, Expr::value(0i16))
        .col_expr(subscribers::Column::Bounced, Expr::value(0i16))
        .col_expr(subscribers::Column::Timestamp, Expr::value(now))
        .filter(subscribers::Column::Email.eq(&email))
        .exec(db)
        .await?;
    Ok(result.rows_affected)
}

/// Typed subscription status for an email/list pair.
pub async fn get_status<C: ConnectionTrait>(
    db: &C,
    email: &str,
    list_id: i32,
) -> AppResult<SubscriptionStatus> {
    let email = email.trim().to_lowercase();
    let row = subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(&email))
        .filter(subscribers::Column::List.eq(list_id))
        .one(db)
        .await?;
    Ok(row
        .as_ref()
        .map(status_of)
        .unwrap_or(SubscriptionStatus::NotInList))
}

/// Count of active (confirmed, non-bounced, non-unsubscribed) subscribers.
pub async fn active_count<C: ConnectionTrait>(db: &C, list_id: i32) -> AppResult<i64> {
    Ok(subscribers::Entity::find()
        .filter(subscribers::Column::List.eq(list_id))
        .filter(StatusFilter::Active.condition())
        .count(db)
        .await? as i64)
}

/// Whether a subscriber row with this email is marked bounced anywhere.
async fn is_email_bounced_globally<C: ConnectionTrait>(db: &C, email: &str) -> AppResult<bool> {
    Ok(subscribers::Entity::find()
        .filter(subscribers::Column::Email.eq(email))
        .filter(subscribers::Column::Bounced.eq(1i16))
        .count(db)
        .await?
        > 0)
}

/// True when `email` is on the brand's suppression list or its domain is
/// blocked; bumps the matching row's `block_attempts`.
async fn is_email_suppressed<C: ConnectionTrait>(
    db: &C,
    app_id: i32,
    email: &str,
) -> AppResult<bool> {
    let now = chrono::Utc::now().timestamp();
    let domain = email.rsplit('@').next().unwrap_or("").to_lowercase();
    if let Some(row) = suppression_list::Entity::find()
        .filter(suppression_list::Column::Email.eq(email))
        .filter(suppression_list::Column::App.eq(app_id))
        .one(db)
        .await?
    {
        let next = row.block_attempts.unwrap_or(0) + 1;
        let mut a: suppression_list::ActiveModel = row.into();
        a.block_attempts = Set(Some(next));
        a.timestamp = Set(Some(now));
        a.update(db).await?;
        return Ok(true);
    }
    if !domain.is_empty()
        && let Some(row) = blocked_domains::Entity::find()
            .filter(blocked_domains::Column::Domain.eq(&domain))
            .filter(blocked_domains::Column::App.eq(app_id))
            .one(db)
            .await?
    {
        let next = row.block_attempts.unwrap_or(0) + 1;
        let mut a: blocked_domains::ActiveModel = row.into();
        a.block_attempts = Set(Some(next));
        a.timestamp = Set(Some(now));
        a.update(db).await?;
        return Ok(true);
    }
    Ok(false)
}

/// Fast email syntax check; strict validation is left to the SMTP server.
pub fn is_valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.is_empty() || email.len() > 254 || email.contains(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = email.rsplit_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !local.contains('@')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(
        confirmed: i16,
        unsub: i16,
        bounced: i16,
        complaint: i16,
        soft: i32,
    ) -> subscribers::Model {
        subscribers::Model {
            id: 1,
            user_id: None,
            name: None,
            email: Some("a@b.co".into()),
            list: Some(1),
            custom_fields: None,
            unsubscribed: Some(unsub),
            bounced: Some(bounced),
            bounce_soft: Some(soft),
            complaint: Some(complaint),
            confirmed: Some(confirmed),
            last_campaign: None,
            last_ares: None,
            timestamp: None,
            join_date: None,
            message_id: None,
            ip: None,
            country: None,
            referrer: None,
            method: None,
            added_via: None,
            notes: None,
            gdpr: None,
        }
    }

    #[test]
    fn status_precedence() {
        assert_eq!(
            status_of(&sub(1, 0, 0, 0, 0)),
            SubscriptionStatus::Subscribed
        );
        assert_eq!(
            status_of(&sub(0, 0, 0, 0, 0)),
            SubscriptionStatus::Unconfirmed
        );
        assert_eq!(
            status_of(&sub(1, 1, 0, 0, 0)),
            SubscriptionStatus::Unsubscribed
        );
        assert_eq!(status_of(&sub(1, 1, 1, 0, 0)), SubscriptionStatus::Bounced);
        assert_eq!(
            status_of(&sub(1, 0, 1, 1, 0)),
            SubscriptionStatus::Complained
        );
        assert_eq!(
            status_of(&sub(1, 0, 0, 0, 2)),
            SubscriptionStatus::SoftBounced
        );
    }

    #[test]
    fn source_round_trip() {
        for s in [Source::App, Source::Api, Source::Form, Source::Import] {
            assert_eq!(Source::from_db(Some(s.as_db())), s);
        }
        assert_eq!(Source::from_db(None), Source::Unknown);
    }

    #[test]
    fn email_validation() {
        assert!(is_valid_email("a@b.co"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("a b@c.de"));
        assert!(!is_valid_email("@c.de"));
        assert!(!is_valid_email("a@.de"));
    }

    fn fields() -> Vec<CustomField> {
        crate::services::lists::parse_custom_fields("City:Text%s%Birthday:Date")
    }

    #[test]
    fn import_with_header_maps_columns() {
        let csv = "\u{feff}Name,EMAIL,birthday,ignored\nJane,JANE@x.io,2000-01-02,z\n,bad,,\n\n";
        let rows = parse_import(csv.as_bytes(), true, &fields()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].email, "jane@x.io");
        assert_eq!(rows[0].name.as_deref(), Some("Jane"));
        assert_eq!(rows[0].custom, vec![(1, "946771200".to_string())]);
        assert!(rows[0].error.is_none());
        assert!(rows[1].error.is_some());
    }

    #[test]
    fn import_without_header_is_positional() {
        let rows = parse_import(b"a@b.co,Al,Paris", false, &fields()).unwrap();
        assert_eq!(rows[0].custom, vec![(0, "Paris".to_string())]);
        assert_eq!(pack_row(&fields(), None, &rows[0].custom), "Paris%s%");
    }

    #[test]
    fn import_header_requires_email() {
        assert!(parse_import(b"name\nx", true, &fields()).is_err());
    }

    #[test]
    fn csv_export_escapes_formulas() {
        let mut s = sub(1, 0, 0, 0, 0);
        s.name = Some("=cmd()".into());
        s.custom_fields = Some("Paris%s%946771200".into());
        let out = String::from_utf8(rows_to_csv(&[s], &fields()).unwrap()).unwrap();
        assert!(out.starts_with("email,name,status,country,joined,gdpr,City,Birthday\n"));
        assert!(out.contains("'=cmd()"));
        assert!(out.contains("2000-01-02"));
    }

    #[test]
    fn status_filter_parse() {
        assert_eq!(StatusFilter::parse("Active"), StatusFilter::Active);
        assert_eq!(StatusFilter::parse("spam"), StatusFilter::Complained);
        assert_eq!(StatusFilter::parse("?"), StatusFilter::All);
    }
}
