//! Autoresponders (drip sequences attached to a list) and their emails.
//!
//! Every public operation takes the calling [`Actor`]; ownership goes
//! through [`authz`] and the sub-user area is `lists:*` scopes.
//!
//! Storage: `ares.type` 0 = relative to the subscribe date, 1 = relative to
//! a DATE custom field (`ares.custom_field`). An email's delay is the legacy
//! `time_condition` string (`"3 days"`, empty = immediately).

use std::collections::HashMap;
use std::path::Path;

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DatabaseConnection,
    EntityTrait, QueryFilter, QueryOrder, TransactionTrait,
};

use crate::services::content_versions::{self as cvs, Snapshot, VersionMode};

use crate::auth::{Actor, Scope};
use crate::database::entities::{
    ares, ares_email_sends, ares_emails, links, lists, seg, tracking_events,
};
use crate::services::attachments::{self, Owner, StoredAttachment};
use crate::services::authz;
use crate::services::campaigns::{EmailContent, ids_csv, is_valid_email, parse_ids};
use crate::services::pagination::{Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

// ── Types ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AresType {
    Signup,
    CustomFieldDate,
}

impl AresType {
    pub fn of(a: &ares::Model) -> Self {
        if a.r#type.unwrap_or(0) == 1 {
            Self::CustomFieldDate
        } else {
            Self::Signup
        }
    }

    fn code(self) -> i32 {
        match self {
            Self::Signup => 0,
            Self::CustomFieldDate => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayUnit {
    Minutes,
    Hours,
    Days,
    Weeks,
    Months,
}

impl DelayUnit {
    fn word(self) -> &'static str {
        match self {
            Self::Minutes => "minutes",
            Self::Hours => "hours",
            Self::Days => "days",
            Self::Weeks => "weeks",
            Self::Months => "months",
        }
    }
}

/// Encode a delay as the legacy `time_condition` string.
pub fn format_delay(amount: i32, unit: DelayUnit) -> String {
    if amount <= 0 {
        String::new()
    } else {
        format!("{amount} {}", unit.word())
    }
}

/// Decode `time_condition` into `(amount, unit)`. Unknown → immediately.
pub fn parse_delay(raw: &str) -> (i32, DelayUnit) {
    let lower = raw.trim().to_ascii_lowercase();
    let mut parts = lower.split_whitespace();
    let Some(n) = parts.next().and_then(|n| n.parse::<i32>().ok()) else {
        return (0, DelayUnit::Days);
    };
    let unit = match parts.next().unwrap_or("days").trim_end_matches('s') {
        "minute" | "min" => DelayUnit::Minutes,
        "hour" | "hr" => DelayUnit::Hours,
        "week" => DelayUnit::Weeks,
        "month" => DelayUnit::Months,
        _ => DelayUnit::Days,
    };
    (n.max(0), unit)
}

/// Offset in seconds for `time_condition` (`None` if unparseable).
/// Empty string = 0 (immediately).
pub fn parse_time_condition(raw: &str) -> Option<i64> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Some(0);
    }
    let mut parts = lower.split_whitespace();
    let n: i64 = parts.next()?.parse().ok()?;
    let unit = parts.next().unwrap_or("days");
    let secs = match unit.trim_end_matches('s') {
        "second" | "sec" => 1,
        "minute" | "min" => 60,
        "hour" | "hr" => 3_600,
        "day" => 86_400,
        "week" => 7 * 86_400,
        "month" => 30 * 86_400,
        "year" => 365 * 86_400,
        _ => return None,
    };
    Some(n * secs)
}

#[derive(Debug, Clone, Default)]
pub struct CreateAutoresponder {
    pub list_id: i32,
    pub name: String,
    pub kind: Option<AresType>,
    pub custom_field: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EmailInput {
    pub subject: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub delay_amount: i32,
    pub delay_unit: DelayUnit,
    pub timezone: Option<String>,
    pub track_opens: bool,
    pub track_clicks: bool,
    /// `None` leaves the segments unchanged.
    pub segment_ids: Option<Vec<i32>>,
    pub excluded_segment_ids: Option<Vec<i32>>,
    pub content: Option<EmailContent>,
}

fn name_field(field: &str, v: &str, max: usize) -> AppResult<String> {
    let v = v.trim();
    if v.is_empty() {
        return Err(AppError::validation(field, "This field is required"));
    }
    if v.chars().count() > max {
        return Err(AppError::validation(
            field,
            format!("Must be at most {max} characters"),
        ));
    }
    Ok(v.to_string())
}

fn opt_email(field: &str, v: Option<String>) -> AppResult<Option<String>> {
    match v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(e) if !is_valid_email(&e) => {
            Err(AppError::validation(field, "Enter a valid email address"))
        }
        other => Ok(other),
    }
}

// ── Autoresponders ──────────────────────────────────────────────────────────

/// Autoresponders of every list in a brand.
pub async fn list_for_brand<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<ares::Model>> {
    use sea_orm::sea_query::{Expr, ExprTrait, Query};
    actor.require(Scope::AutorespondersRead)?;
    authz::brand(db, actor, brand_id).await?;
    let select = ares::Entity::find()
        .filter(
            Expr::col(ares::Column::List).in_subquery(
                Query::select()
                    .column(lists::Column::Id)
                    .from(lists::Entity)
                    .and_where(Expr::col(lists::Column::App).eq(brand_id))
                    .to_owned(),
            ),
        )
        .order_by_asc(ares::Column::Id);
    crate::services::pagination::fetch(db, select, page).await
}

/// Autoresponders of one list.
pub async fn list_for_list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    page: PageRequest,
) -> AppResult<Page<ares::Model>> {
    actor.require(Scope::AutorespondersRead)?;
    authz::list(db, actor, list_id).await?;
    let select = ares::Entity::find()
        .filter(ares::Column::List.eq(list_id))
        .order_by_asc(ares::Column::Id);
    crate::services::pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<(ares::Model, lists::Model)> {
    actor.require(Scope::AutorespondersRead)?;
    authz::autoresponder(db, actor, id).await
}

fn check_custom_field(list: &lists::Model, name: &str) -> AppResult<String> {
    use crate::services::lists::{CustomFieldType, parse_custom_fields};
    let fields = parse_custom_fields(list.custom_fields.as_deref().unwrap_or(""));
    match fields
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(name.trim()))
    {
        Some(f) if f.kind == CustomFieldType::Date => Ok(f.name.clone()),
        Some(_) => Err(AppError::validation(
            "customField",
            "The custom field must be a DATE field",
        )),
        None => Err(AppError::validation("customField", "Unknown custom field")),
    }
}

pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    input: CreateAutoresponder,
) -> AppResult<ares::Model> {
    actor.require(Scope::AutorespondersWrite)?;
    let list = authz::list(db, actor, input.list_id).await?;
    let name = name_field("name", &input.name, 100)?;
    let kind = input.kind.unwrap_or(AresType::Signup);
    let custom_field = match kind {
        AresType::Signup => None,
        AresType::CustomFieldDate => {
            let f = input
                .custom_field
                .filter(|f| !f.trim().is_empty())
                .ok_or_else(|| AppError::validation("customField", "Choose a DATE custom field"))?;
            Some(check_custom_field(&list, &f)?)
        }
    };
    Ok(ares::ActiveModel {
        name: Set(Some(name)),
        list: Set(Some(list.id)),
        r#type: Set(Some(kind.code())),
        custom_field: Set(custom_field),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn rename<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    name: &str,
) -> AppResult<ares::Model> {
    actor.require(Scope::AutorespondersWrite)?;
    let (row, _) = authz::autoresponder(db, actor, id).await?;
    let mut a: ares::ActiveModel = row.into();
    a.name = Set(Some(name_field("name", name, 100)?));
    Ok(a.update(db).await?)
}

/// Delete rows belonging to the given emails (links, events, send log).
async fn delete_email_rows<C: ConnectionTrait>(db: &C, ids: &[i32]) -> AppResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    for id in ids {
        cvs::delete_for(db, cvs::Owner::ares_email(*id)).await?;
    }
    links::Entity::delete_many()
        .filter(links::Column::AresEmailsId.is_in(ids.iter().copied()))
        .exec(db)
        .await?;
    tracking_events::Entity::delete_many()
        .filter(tracking_events::Column::AresEmailId.is_in(ids.iter().copied()))
        .exec(db)
        .await?;
    ares_email_sends::Entity::delete_many()
        .filter(ares_email_sends::Column::AresEmailId.is_in(ids.iter().copied()))
        .exec(db)
        .await?;
    ares_emails::Entity::delete_many()
        .filter(ares_emails::Column::Id.is_in(ids.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}

/// Delete an autoresponder with all its emails (one transaction).
pub async fn delete(
    db: &DatabaseConnection,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<()> {
    actor.require(Scope::AutorespondersWrite)?;
    authz::autoresponder(db, actor, id).await?;
    let email_ids: Vec<i32> = ares_emails::Entity::find()
        .filter(ares_emails::Column::AresId.eq(id))
        .all(db)
        .await?
        .into_iter()
        .map(|e| e.id)
        .collect();
    let txn = db.begin().await?;
    delete_email_rows(&txn, &email_ids).await?;
    ares::Entity::delete_by_id(id).exec(&txn).await?;
    txn.commit().await?;
    for eid in email_ids {
        attachments::delete_all(uploads, Owner::AresEmail(eid)).await;
    }
    Ok(())
}

// ── Emails ──────────────────────────────────────────────────────────────────

/// Delay of an email in seconds (sort key).
pub fn delay_secs(e: &ares_emails::Model) -> i64 {
    parse_time_condition(e.time_condition.as_deref().unwrap_or("")).unwrap_or(0)
}

/// Emails of an autoresponder, ordered by delay.
pub async fn list_emails<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    ares_id: i32,
    page: PageRequest,
) -> AppResult<Page<ares_emails::Model>> {
    actor.require(Scope::AutorespondersRead)?;
    authz::autoresponder(db, actor, ares_id).await?;
    let mut rows = ares_emails::Entity::find()
        .filter(ares_emails::Column::AresId.eq(ares_id))
        .order_by_asc(ares_emails::Column::Id)
        .all(db)
        .await?;
    rows.sort_by_key(|e| (delay_secs(e), e.id));
    Ok(Page::from_vec(rows, page))
}

pub async fn get_email<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
) -> AppResult<(ares_emails::Model, ares::Model, lists::Model)> {
    actor.require(Scope::AutorespondersRead)?;
    authz::autoresponder_email(db, actor, id).await
}

/// Segments must exist in the brand and belong to the autoresponder's list.
async fn check_segments<C: ConnectionTrait>(
    db: &C,
    list: &lists::Model,
    field: &str,
    ids: &[i32],
) -> AppResult<()> {
    authz::segments_in_brand(db, list.app.unwrap_or_default(), ids).await?;
    if ids.is_empty() {
        return Ok(());
    }
    let rows = seg::Entity::find()
        .filter(seg::Column::Id.is_in(ids.iter().copied()))
        .all(db)
        .await?;
    if rows.iter().any(|s| s.list != Some(list.id)) {
        return Err(AppError::validation(
            field,
            "Segments must belong to the autoresponder's list",
        ));
    }
    Ok(())
}

async fn apply_input<C: ConnectionTrait>(
    db: &C,
    list: &lists::Model,
    a: &mut ares_emails::ActiveModel,
    input: EmailInput,
) -> AppResult<()> {
    let subject = name_field("subject", &input.subject, 500)?;
    crate::services::personalization::validate("subject", &subject)?;
    a.title = Set(Some(subject));
    a.from_name = Set(input
        .from_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty()));
    a.from_email = Set(opt_email("fromEmail", input.from_email)?);
    a.reply_to = Set(opt_email("replyTo", input.reply_to)?);
    if !(0..=100_000).contains(&input.delay_amount) {
        return Err(AppError::validation(
            "delayAmount",
            "Enter a delay between 0 and 100000",
        ));
    }
    a.time_condition = Set(Some(format_delay(input.delay_amount, input.delay_unit)));
    let tz = match input
        .timezone
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
    {
        Some(t) => Some(
            t.parse::<chrono_tz::Tz>()
                .map_err(|_| AppError::validation("timezone", "Unknown timezone"))?
                .name()
                .to_string(),
        ),
        None => None,
    };
    a.timezone = Set(tz);
    a.opens_tracking = Set(Some(input.track_opens as i16));
    a.links_tracking = Set(Some(input.track_clicks as i16));
    if let Some(ids) = input.segment_ids {
        let ids = parse_ids(ids_csv(&ids).as_deref());
        check_segments(db, list, "segmentIds", &ids).await?;
        a.segs = Set(ids_csv(&ids));
    }
    if let Some(ids) = input.excluded_segment_ids {
        let ids = parse_ids(ids_csv(&ids).as_deref());
        check_segments(db, list, "excludedSegmentIds", &ids).await?;
        a.segs_excl = Set(ids_csv(&ids));
    }
    if let Some(c) = input.content {
        set_content(a, c)?;
    }
    Ok(())
}

/// Apply `c` to `a` under its format's rules (see `services::email_content`).
fn set_content(a: &mut ares_emails::ActiveModel, c: EmailContent) -> AppResult<()> {
    let stored = |v: &sea_orm::ActiveValue<Option<String>>| match v {
        sea_orm::ActiveValue::Set(v) | sea_orm::ActiveValue::Unchanged(v) => v.clone(),
        sea_orm::ActiveValue::NotSet => None,
    };
    let body = crate::services::email_content::merge(
        c.format,
        Some(c.html),
        c.plain_text,
        stored(&a.html_text).as_deref(),
        stored(&a.plain_text).as_deref(),
    )?;
    a.body_format = Set(c.format);
    if let Some(v) = body.html {
        a.html_text = Set(Some(v));
    }
    if let Some(v) = body.plain {
        a.plain_text = Set(Some(v));
    }
    if body.replace_design {
        a.template_json = Set(c.template_json);
    }
    Ok(())
}

/// Create an email (disabled until explicitly enabled, so the owner can
/// review it first).
/// Record an automatic version of an email's content (in the caller's
/// transaction).
async fn record_version<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    e: &ares_emails::Model,
    brand_id: i32,
    mode: VersionMode,
) -> AppResult<crate::database::entities::content_versions::Model> {
    cvs::record(
        db,
        actor,
        cvs::Owner::ares_email(e.id),
        brand_id,
        Snapshot {
            template_json: e.template_json.clone(),
            html: e.html_text.clone(),
            plain_text: e.plain_text.clone(),
            subject: e.title.clone(),
            format: e.body_format,
        },
        mode,
    )
    .await
}

pub async fn create_email(
    db: &DatabaseConnection,
    actor: &Actor,
    ares_id: i32,
    input: EmailInput,
) -> AppResult<ares_emails::Model> {
    actor.require(Scope::AutorespondersWrite)?;
    let (ar, list) = authz::autoresponder(db, actor, ares_id).await?;
    let mut a = ares_emails::ActiveModel {
        ares_id: Set(Some(ar.id)),
        created: Set(Some(chrono::Utc::now().timestamp())),
        recipients: Set(Some(0)),
        enabled: Set(Some(0)),
        wysiwyg: Set(Some(1)),
        ..Default::default()
    };
    let has_content = input.content.is_some();
    apply_input(db, &list, &mut a, input).await?;
    let txn = db.begin().await?;
    let row = a.insert(&txn).await?;
    if has_content {
        record_version(
            &txn,
            actor,
            &row,
            list.app.unwrap_or_default(),
            VersionMode::Auto,
        )
        .await?;
    }
    txn.commit().await?;
    Ok(row)
}

pub async fn update_email(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    input: EmailInput,
) -> AppResult<ares_emails::Model> {
    actor.require(Scope::AutorespondersWrite)?;
    let (row, _, list) = authz::autoresponder_email(db, actor, id).await?;
    let has_content = input.content.is_some();
    let mut a: ares_emails::ActiveModel = row.into();
    apply_input(db, &list, &mut a, input).await?;
    let txn = db.begin().await?;
    let row = a.update(&txn).await?;
    if has_content {
        record_version(
            &txn,
            actor,
            &row,
            list.app.unwrap_or_default(),
            VersionMode::Auto,
        )
        .await?;
    }
    txn.commit().await?;
    Ok(row)
}

pub async fn update_email_content(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    content: EmailContent,
) -> AppResult<ares_emails::Model> {
    Ok(
        update_email_content_with(db, actor, id, content, VersionMode::Auto)
            .await?
            .0,
    )
}

/// Save an email's content and record a version (`mode`) in one transaction.
pub async fn update_email_content_with(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    content: EmailContent,
    mode: VersionMode,
) -> AppResult<(
    ares_emails::Model,
    crate::database::entities::content_versions::Model,
)> {
    actor.require(Scope::AutorespondersWrite)?;
    let (row, _, list) = authz::autoresponder_email(db, actor, id).await?;
    let mut a: ares_emails::ActiveModel = row.into();
    set_content(&mut a, content)?;
    let txn = db.begin().await?;
    let row = a.update(&txn).await?;
    let version = record_version(&txn, actor, &row, list.app.unwrap_or_default(), mode).await?;
    txn.commit().await?;
    Ok((row, version))
}

pub async fn set_email_enabled<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    enabled: bool,
) -> AppResult<ares_emails::Model> {
    actor.require(Scope::AutorespondersWrite)?;
    let (row, _, _) = authz::autoresponder_email(db, actor, id).await?;
    if enabled
        && !crate::services::email_content::has_body(
            row.body_format,
            row.html_text.as_deref(),
            row.plain_text.as_deref(),
        )
    {
        let field = if row.body_format.has_html() {
            "html"
        } else {
            "plainText"
        };
        return Err(AppError::validation(
            field,
            "Add content before enabling the email",
        ));
    }
    let mut a: ares_emails::ActiveModel = row.into();
    a.enabled = Set(Some(enabled as i16));
    Ok(a.update(db).await?)
}

/// Copy an email (disabled, counters reset, attachments copied).
pub async fn duplicate_email<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<ares_emails::Model> {
    actor.require(Scope::AutorespondersWrite)?;
    let (row, _, _) = authz::autoresponder_email(db, actor, id).await?;
    let copy = ares_emails::ActiveModel {
        ares_id: Set(row.ares_id),
        from_name: Set(row.from_name.clone()),
        from_email: Set(row.from_email.clone()),
        reply_to: Set(row.reply_to.clone()),
        title: Set(row.title.clone().map(|t| format!("{t} (copy)"))),
        plain_text: Set(row.plain_text.clone()),
        html_text: Set(row.html_text.clone()),
        template_json: Set(row.template_json.clone()),
        body_format: Set(row.body_format),
        query_string: Set(row.query_string.clone()),
        time_condition: Set(row.time_condition.clone()),
        timezone: Set(row.timezone.clone()),
        created: Set(Some(chrono::Utc::now().timestamp())),
        recipients: Set(Some(0)),
        wysiwyg: Set(row.wysiwyg),
        opens_tracking: Set(row.opens_tracking),
        links_tracking: Set(row.links_tracking),
        enabled: Set(Some(0)),
        segs: Set(row.segs.clone()),
        segs_excl: Set(row.segs_excl.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    if let Err(e) =
        attachments::copy_all(uploads, Owner::AresEmail(row.id), Owner::AresEmail(copy.id)).await
    {
        tracing::warn!(error = %e, email = row.id, "failed to copy attachments");
    }
    Ok(copy)
}

pub async fn delete_email(
    db: &DatabaseConnection,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<()> {
    actor.require(Scope::AutorespondersWrite)?;
    authz::autoresponder_email(db, actor, id).await?;
    let txn = db.begin().await?;
    delete_email_rows(&txn, &[id]).await?;
    txn.commit().await?;
    attachments::delete_all(uploads, Owner::AresEmail(id)).await;
    Ok(())
}

/// Included (`excluded = false`) or excluded segments of an email.
pub async fn email_segments<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    excluded: bool,
    page: PageRequest,
) -> AppResult<Page<seg::Model>> {
    actor.require(Scope::AutorespondersRead)?;
    let (row, _, _) = authz::autoresponder_email(db, actor, id).await?;
    let ids = parse_ids(if excluded {
        row.segs_excl.as_deref()
    } else {
        row.segs.as_deref()
    });
    if ids.is_empty() {
        return Ok(Page::from_vec(Vec::new(), page));
    }
    let select = seg::Entity::find()
        .filter(seg::Column::Id.is_in(ids))
        .order_by_asc(seg::Column::Id);
    crate::services::pagination::fetch(db, select, page).await
}

// ── Attachments ─────────────────────────────────────────────────────────────

pub async fn attachments<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
) -> AppResult<Vec<StoredAttachment>> {
    actor.require(Scope::AutorespondersRead)?;
    authz::autoresponder_email(db, actor, id).await?;
    Ok(attachments::list(uploads, Owner::AresEmail(id)).await)
}

pub async fn upload_attachment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
    filename: &str,
    bytes: &[u8],
) -> AppResult<Vec<StoredAttachment>> {
    actor.require(Scope::AutorespondersWrite)?;
    let (_, _, list) = authz::autoresponder_email(db, actor, id).await?;
    let brand = authz::brand(db, actor, list.app.unwrap_or_default()).await?;
    let owner = Owner::AresEmail(id);
    crate::services::campaigns::check_attachment(&brand, uploads, owner, filename, bytes).await?;
    attachments::save(uploads, owner, filename, bytes).await?;
    Ok(attachments::list(uploads, owner).await)
}

pub async fn delete_attachment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
    filename: &str,
) -> AppResult<Vec<StoredAttachment>> {
    actor.require(Scope::AutorespondersWrite)?;
    authz::autoresponder_email(db, actor, id).await?;
    let owner = Owner::AresEmail(id);
    attachments::delete(uploads, owner, filename).await?;
    Ok(attachments::list(uploads, owner).await)
}

pub async fn read_attachment<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    uploads: &Path,
    id: i32,
    filename: &str,
) -> AppResult<(Vec<u8>, String)> {
    actor.require(Scope::AutorespondersRead)?;
    authz::autoresponder_email(db, actor, id).await?;
    attachments::read(uploads, Owner::AresEmail(id), filename)
        .await
        .ok_or_else(|| AppError::not_found("attachment"))
}

// ── Scheduler helpers (system, no actor) ────────────────────────────────────

/// Every enabled autoresponder email with its autoresponder and list.
pub(crate) async fn enabled_emails(
    db: &DatabaseConnection,
) -> AppResult<Vec<(ares_emails::Model, ares::Model, lists::Model)>> {
    let emails = ares_emails::Entity::find()
        .filter(ares_emails::Column::Enabled.eq(1i16))
        .order_by_asc(ares_emails::Column::Id)
        .all(db)
        .await?;
    let ares_ids: Vec<i32> = emails.iter().filter_map(|e| e.ares_id).collect();
    let ars: HashMap<i32, ares::Model> = ares::Entity::find()
        .filter(ares::Column::Id.is_in(ares_ids))
        .all(db)
        .await?
        .into_iter()
        .map(|a| (a.id, a))
        .collect();
    let list_ids: Vec<i32> = ars.values().filter_map(|a| a.list).collect();
    let ls: HashMap<i32, lists::Model> = lists::Entity::find()
        .filter(lists::Column::Id.is_in(list_ids))
        .all(db)
        .await?
        .into_iter()
        .map(|l| (l.id, l))
        .collect();
    Ok(emails
        .into_iter()
        .filter_map(|e| {
            let a = ars.get(&e.ares_id?)?.clone();
            let l = ls.get(&a.list?)?.clone();
            Some((e, a, l))
        })
        .collect())
}

// ── Web version ─────────────────────────────────────────────────────────────

/// Public "view in browser" page of an autoresponder email
/// (`/w/ar/:ares_email/:subscriber`), personalised for the subscriber.
/// Token-gated like the campaign web version: a subscriber who isn't on the
/// autoresponder's list (or token `0`) gets a generic rendering.
pub async fn web_version(
    db: &DatabaseConnection,
    app_url: &str,
    ares_email_id: i32,
    subscriber_id: i32,
) -> AppResult<String> {
    use crate::database::entities::{apps, subscribers};
    use crate::services::personalization::{self as p, Context};
    let not_found = || AppError::not_found(format!("autoresponder email {ares_email_id}"));
    let email = ares_emails::Entity::find_by_id(ares_email_id)
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let ar = ares::Entity::find_by_id(email.ares_id.unwrap_or_default())
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let list = lists::Entity::find_by_id(ar.list.unwrap_or_default())
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let sub = if subscriber_id > 0 {
        subscribers::Entity::find_by_id(subscriber_id)
            .one(db)
            .await?
            .filter(|s| s.list == Some(list.id))
    } else {
        None
    };
    let segments = match &sub {
        Some(s) => {
            p::SegmentCache::enabled()
                .segments_of(db, list.id, s.id)
                .await
        }
        None => Vec::new(),
    };
    let brand_name = match list.app {
        Some(id) => apps::Entity::find_by_id(id)
            .one(db)
            .await?
            .and_then(|b| b.app_name),
        None => None,
    };
    let sub = sub.unwrap_or_else(|| crate::services::preview::dummy_subscriber("", ""));
    let ctx = Context::build(
        &sub,
        list.id,
        0,
        list.custom_fields.as_deref().unwrap_or(""),
        app_url,
    )
    .with_ares_email(email.id)
    .with_brand(brand_name.unwrap_or_default())
    .with_list(list.name.clone().unwrap_or_default())
    .with_segments(segments);
    let ctx = ctx.clone().with_campaign(
        p::render(email.title.as_deref().unwrap_or(""), &ctx),
        ar.name.clone().unwrap_or_default(),
    );
    if !email.body_format.has_html() {
        let text = email.plain_text.unwrap_or_default();
        return Ok(crate::services::plain_text::to_web_html(&p::render_text(
            &p::Prepared::new(&text),
            &ctx,
        )));
    }
    let html = email
        .html_text
        .filter(|h| !h.trim().is_empty())
        .unwrap_or_else(|| "<p>No content.</p>".into());
    Ok(p::render(&html, &ctx))
}

/// Legacy `/w/<campaign 0>/:subscriber` links (autoresponder emails sent
/// before `/w/ar/…`): the subscriber's most recent autoresponder email.
pub async fn legacy_web_version(
    db: &DatabaseConnection,
    app_url: &str,
    subscriber_id: i32,
) -> AppResult<String> {
    let last = ares_email_sends::Entity::find()
        .filter(ares_email_sends::Column::SubscriberId.eq(subscriber_id))
        .order_by_desc(ares_email_sends::Column::SentAt)
        .one(db)
        .await?
        .ok_or_else(|| AppError::not_found("autoresponder email"))?;
    web_version(db, app_url, last.ares_email_id, subscriber_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_time_conditions() {
        assert_eq!(parse_time_condition(""), Some(0));
        assert_eq!(parse_time_condition("3 days"), Some(3 * 86_400));
        assert_eq!(parse_time_condition("+3 days"), Some(3 * 86_400));
        assert_eq!(parse_time_condition("2 hour"), Some(2 * 3_600));
        assert_eq!(parse_time_condition("30 minutes"), Some(30 * 60));
        assert_eq!(parse_time_condition("1 week"), Some(7 * 86_400));
        assert_eq!(parse_time_condition("garbage"), None);
    }

    #[test]
    fn delay_roundtrip() {
        for unit in [
            DelayUnit::Minutes,
            DelayUnit::Hours,
            DelayUnit::Days,
            DelayUnit::Weeks,
            DelayUnit::Months,
        ] {
            let s = format_delay(5, unit);
            assert_eq!(parse_delay(&s), (5, unit));
            assert!(parse_time_condition(&s).unwrap() > 0);
        }
        assert_eq!(format_delay(0, DelayUnit::Hours), "");
        assert_eq!(parse_delay(""), (0, DelayUnit::Days));
        assert_eq!(parse_delay("1 hour"), (1, DelayUnit::Hours));
        assert_eq!(parse_delay("2"), (2, DelayUnit::Days));
    }
}

#[cfg(test)]
mod web_version_tests {
    use super::*;
    use crate::database::entities::subscribers;
    use crate::utils::opaque_id::{AresEmail, OpaqueId, Subscriber};

    /// `/w/ar/…` renders the autoresponder email for its subscriber; old
    /// campaign-0 links resolve to the subscriber's latest autoresponder
    /// email. Needs `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_autoresponder_web_version() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        crate::utils::crypto::init_secret("test-secret-key-for-unit-tests-32b");
        let app = "https://m.example.com";
        let list = lists::ActiveModel {
            name: Set(Some("AR list".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let other = lists::ActiveModel {
            name: Set(Some("Other".into())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let ar = ares::ActiveModel {
            name: Set(Some("Welcome series".into())),
            list: Set(Some(list.id)),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let email = ares_emails::ActiveModel {
            ares_id: Set(Some(ar.id)),
            title: Set(Some("Hi".into())),
            html_text: Set(Some(
                "<p>Hello [Email]</p><a href=\"[webversion]\">web</a>".into(),
            )),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let sub = |list_id: i32, addr: &str| subscribers::ActiveModel {
            email: Set(Some(addr.into())),
            list: Set(Some(list_id)),
            ..Default::default()
        };
        let reader = sub(list.id, "reader@example.com")
            .insert(&db)
            .await
            .unwrap();
        let outsider = sub(other.id, "outsider@example.com")
            .insert(&db)
            .await
            .unwrap();

        let page = web_version(&db, app, email.id, reader.id).await.unwrap();
        assert!(page.contains("Hello reader@example.com"), "{page}");
        let self_link = format!(
            "{app}/w/ar/{}/{}",
            OpaqueId::<AresEmail>::new(email.id),
            OpaqueId::<Subscriber>::new(reader.id)
        );
        assert!(page.contains(&self_link), "{page}");
        // Not on the autoresponder's list: generic rendering.
        let page = web_version(&db, app, email.id, outsider.id).await.unwrap();
        assert!(!page.contains("outsider@example.com"), "{page}");
        assert!(matches!(
            web_version(&db, app, i32::MAX, reader.id).await,
            Err(AppError::NotFound(_))
        ));

        // Legacy `/w/<campaign 0>/…`: latest autoresponder email sent.
        assert!(matches!(
            legacy_web_version(&db, app, reader.id).await,
            Err(AppError::NotFound(_))
        ));
        ares_email_sends::ActiveModel {
            ares_email_id: Set(email.id),
            subscriber_id: Set(reader.id),
            sent_at: Set(chrono::Utc::now().timestamp()),
        }
        .insert(&db)
        .await
        .unwrap();
        let page = legacy_web_version(&db, app, reader.id).await.unwrap();
        assert!(page.contains("Hello reader@example.com"), "{page}");

        ares_email_sends::Entity::delete_many()
            .filter(ares_email_sends::Column::SubscriberId.eq(reader.id))
            .exec(&db)
            .await
            .unwrap();
        for id in [reader.id, outsider.id] {
            subscribers::Entity::delete_by_id(id)
                .exec(&db)
                .await
                .unwrap();
        }
        ares_emails::Entity::delete_by_id(email.id)
            .exec(&db)
            .await
            .unwrap();
        ares::Entity::delete_by_id(ar.id).exec(&db).await.unwrap();
        for id in [list.id, other.id] {
            lists::Entity::delete_by_id(id).exec(&db).await.unwrap();
        }
    }
}
