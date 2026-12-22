//! Mailing lists: CRUD, settings (redirects, list emails, GDPR), custom
//! fields, visibility, counts and growth.
//!
//! Every public operation takes the calling [`Actor`]; ownership is enforced
//! through [`authz`] and the sub-user area via `lists:*` scopes.
//!
//! `lists.custom_fields` is stored in a packed format:
//! `Field1:Type%s%Field2:Type` where `Type` is `Text` or `Date`. Subscriber
//! values (`subscribers.custom_fields`) are packed positionally with the same
//! `%s%` separator, so removing a field also rewrites every subscriber row.

use std::collections::BTreeMap;

use sea_orm::{
    ActiveModelTrait,
    ActiveValue::Set,
    ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect, TransactionTrait,
    sea_query::{Expr, Func},
};

use crate::auth::{Actor, Scope};
use crate::database::entities::{
    apps, ares, ares_emails, lists, rules, seg, seg_cons, skipped_emails, subscribers,
    subscribers_seg, zapier,
};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

// ── Custom fields (pure) ─────────────────────────────────────────────────────

/// One custom-field column on a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomField {
    pub name: String,
    pub kind: CustomFieldType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomFieldType {
    Text,
    Date,
}

impl CustomFieldType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Date => "Date",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "Date" | "date" | "DATE" => Self::Date,
            _ => Self::Text,
        }
    }
}

/// Decode a packed `custom_fields` string into a `Vec<CustomField>`.
pub fn parse_custom_fields(packed: &str) -> Vec<CustomField> {
    packed
        .split("%s%")
        .filter(|s| !s.is_empty())
        .filter_map(|entry| {
            let mut parts = entry.splitn(2, ':');
            let name = parts.next()?.trim().to_string();
            let kind = parts
                .next()
                .map(CustomFieldType::parse)
                .unwrap_or(CustomFieldType::Text);
            if name.is_empty() {
                None
            } else {
                Some(CustomField { name, kind })
            }
        })
        .collect()
}

/// Encode a `Vec<CustomField>` back into the packed format.
pub fn encode_custom_fields(fields: &[CustomField]) -> String {
    fields
        .iter()
        .map(|f| format!("{}:{}", f.name, f.kind.as_str()))
        .collect::<Vec<_>>()
        .join("%s%")
}

/// Custom-field schema of a list.
pub fn custom_fields_of(list: &lists::Model) -> Vec<CustomField> {
    parse_custom_fields(list.custom_fields.as_deref().unwrap_or(""))
}

/// Split a subscriber's packed values into one entry per schema field.
pub fn unpack_values(packed: Option<&str>, fields: &[CustomField]) -> Vec<String> {
    let raw: Vec<&str> = packed.unwrap_or("").split("%s%").collect();
    (0..fields.len())
        .map(|i| raw.get(i).copied().unwrap_or("").to_string())
        .collect()
}

/// Pack per-field values (schema order) for `subscribers.custom_fields`.
pub fn pack_values(values: &[String]) -> String {
    values.join("%s%")
}

/// Normalise a value for storage. DATE values are accepted as ISO dates
/// (`YYYY-MM-DD`) or Unix epochs and stored as epochs (midnight UTC), the
/// legacy format personalization and autoresponders understand.
pub fn normalize_value(field: &str, kind: CustomFieldType, value: &str) -> AppResult<String> {
    let v = value.trim();
    if v.contains("%s%") {
        return Err(AppError::validation(
            "customFields",
            format!("Invalid value for {field}"),
        ));
    }
    match kind {
        CustomFieldType::Date if !v.is_empty() => {
            if v.parse::<i64>().is_ok() {
                return Ok(v.to_string());
            }
            chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|d| d.and_utc().timestamp().to_string())
                .ok_or_else(|| {
                    AppError::validation(
                        "customFields",
                        format!("{field} must be a date (YYYY-MM-DD)"),
                    )
                })
        }
        _ => Ok(v.to_string()),
    }
}

/// Stored value → API value (DATE epochs become `YYYY-MM-DD`).
pub fn display_value(kind: CustomFieldType, raw: &str) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    match kind {
        CustomFieldType::Date => Some(
            raw.parse::<i64>()
                .ok()
                .and_then(day_of)
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| raw.to_string()),
        ),
        CustomFieldType::Text => Some(raw.to_string()),
    }
}

/// Merge `updates` (name → value, case-insensitive) into the existing packed
/// values. Unknown field names are rejected.
pub fn merge_values(
    fields: &[CustomField],
    existing: Option<&str>,
    updates: &[(String, Option<String>)],
) -> AppResult<String> {
    let mut values = unpack_values(existing, fields);
    for (name, value) in updates {
        let idx = fields
            .iter()
            .position(|f| f.name.eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                AppError::validation("customFields", format!("Unknown custom field {name}"))
            })?;
        values[idx] = normalize_value(
            &fields[idx].name,
            fields[idx].kind,
            value.as_deref().unwrap_or(""),
        )?;
    }
    Ok(pack_values(&values))
}

pub(crate) fn validate_field_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::validation("name", "Field name is required"));
    }
    if name.len() > 100 {
        return Err(AppError::validation("name", "Field name is too long"));
    }
    if name.contains("%s%") || name.contains(':') || name.contains('[') || name.contains(']') {
        return Err(AppError::validation(
            "name",
            "Field name may not contain ':', '[', ']' or '%s%'",
        ));
    }
    let lower = name.to_ascii_lowercase();
    if lower == "name" || lower == "email" {
        return Err(AppError::validation(
            "name",
            "name and email are reserved fields",
        ));
    }
    Ok(name.to_string())
}

// ── Counts (pure helpers) ────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListCounts {
    pub active: i64,
    pub unconfirmed: i64,
    pub unsubscribed: i64,
    pub bounced: i64,
    pub soft_bounced: i64,
    pub complained: i64,
    pub total: i64,
}

/// One day of list/brand activity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DailyStat {
    pub date: chrono::NaiveDate,
    pub sent: i64,
    pub opens: i64,
    pub clicks: i64,
    pub subscribed: i64,
    pub unsubscribed: i64,
}

/// Empty daily buckets for the last `days` days (oldest first, ending today).
pub fn day_buckets(days: i64, today: chrono::NaiveDate) -> BTreeMap<chrono::NaiveDate, DailyStat> {
    let days = days.clamp(1, 366);
    (0..days)
        .map(|i| {
            let d = today - chrono::Duration::days(days - 1 - i);
            (
                d,
                DailyStat {
                    date: d,
                    ..Default::default()
                },
            )
        })
        .collect()
}

pub fn day_of(ts: i64) -> Option<chrono::NaiveDate> {
    chrono::DateTime::from_timestamp(ts, 0).map(|d| d.date_naive())
}

// ── Inputs ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct ListEmailSettings {
    pub enabled: bool,
    pub subject: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ListUpdate {
    pub name: String,
    pub double_opt_in: bool,
    pub subscribed_url: Option<String>,
    pub confirm_url: Option<String>,
    pub already_subscribed_url: Option<String>,
    pub unsubscribed_url: Option<String>,
    pub no_consent_url: Option<String>,
    pub reconsent_success_url: Option<String>,
    /// `enabled` is ignored for the confirmation email: it is always sent
    /// for double opt-in lists.
    pub confirmation_email: ListEmailSettings,
    pub thank_you_email: ListEmailSettings,
    pub goodbye_email: ListEmailSettings,
    pub unsubscribe_from_all_lists: bool,
    pub unsubscribe_confirm: bool,
    pub gdpr_enabled: bool,
    pub marketing_permission: Option<String>,
    pub what_to_expect: Option<String>,
}

fn validate_list_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::validation("name", "List name is required"));
    }
    if name.len() > 200 {
        return Err(AppError::validation("name", "List name is too long"));
    }
    Ok(name.to_string())
}

/// Redirect URLs must be absolute http(s) URLs (or empty).
fn validate_url(field: &str, v: Option<String>) -> AppResult<Option<String>> {
    let Some(v) = v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    match url::Url::parse(&v) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => Ok(Some(v)),
        _ => Err(AppError::validation(field, "Enter a full http(s):// URL")),
    }
}

fn nonempty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn flag(b: bool) -> Option<i16> {
    Some(b as i16)
}

// ── Queries ──────────────────────────────────────────────────────────────────

/// Lists of a brand, ordered by name.
pub async fn list_for_brand<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    include_hidden: bool,
    search: Option<&str>,
    page: PageRequest,
) -> AppResult<Page<lists::Model>> {
    actor.require(Scope::ListsRead)?;
    authz::brand(db, actor, brand_id).await?;
    let mut select = lists::Entity::find()
        .filter(lists::Column::App.eq(brand_id))
        .order_by_asc(Func::lower(Expr::col((lists::Entity, lists::Column::Name))))
        .order_by_asc(lists::Column::Id);
    if !include_hidden {
        select = select.filter(
            Condition::any()
                .add(lists::Column::Hide.eq(0i16))
                .add(lists::Column::Hide.is_null()),
        );
    }
    if let Some(q) = search.map(str::trim).filter(|q| !q.is_empty()) {
        use sea_orm::sea_query::extension::postgres::PgExpr;
        select =
            select.filter(Expr::col((lists::Entity, lists::Column::Name)).ilike(like_contains(q)));
    }
    pagination::fetch(db, select, page).await
}

/// `%q%` with LIKE metacharacters escaped.
pub fn like_contains(q: &str) -> String {
    let escaped = q
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<lists::Model> {
    actor.require(Scope::ListsRead)?;
    authz::list(db, actor, id).await
}

/// Subscriber counts per state for `list` (already authorized).
pub async fn counts<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list: &lists::Model,
) -> AppResult<ListCounts> {
    actor.require(Scope::ListsRead)?;
    use subscribers::Column as S;
    let base = || subscribers::Entity::find().filter(S::List.eq(list.id));
    let total = base().count(db).await? as i64;
    let active = base()
        .filter(S::Confirmed.eq(1i16))
        .filter(S::Unsubscribed.eq(0i16))
        .filter(S::Bounced.eq(0i16))
        .filter(S::Complaint.eq(0i16))
        .count(db)
        .await? as i64;
    let unconfirmed = base()
        .filter(
            Condition::any()
                .add(S::Confirmed.eq(0i16))
                .add(S::Confirmed.is_null()),
        )
        .filter(S::Unsubscribed.eq(0i16))
        .filter(S::Bounced.eq(0i16))
        .filter(S::Complaint.eq(0i16))
        .count(db)
        .await? as i64;
    let unsubscribed = base().filter(S::Unsubscribed.eq(1i16)).count(db).await? as i64;
    let bounced = base().filter(S::Bounced.eq(1i16)).count(db).await? as i64;
    let soft_bounced = base()
        .filter(S::BounceSoft.gt(0))
        .filter(S::Bounced.eq(0i16))
        .count(db)
        .await? as i64;
    let complained = base().filter(S::Complaint.eq(1i16)).count(db).await? as i64;
    Ok(ListCounts {
        active,
        unconfirmed,
        unsubscribed,
        bounced,
        soft_bounced,
        complained,
        total,
    })
}

/// Daily subscribe/unsubscribe activity for the last `days` days.
/// (`sent`/`opens`/`clicks` are brand-level and stay 0 here.)
pub async fn growth<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list: &lists::Model,
    days: i64,
) -> AppResult<Vec<DailyStat>> {
    actor.require(Scope::ListsRead)?;
    let today = chrono::Utc::now().date_naive();
    let mut buckets = day_buckets(days, today);
    let first = *buckets.keys().next().expect("at least one bucket");
    let cutoff = first
        .and_hms_opt(0, 0, 0)
        .map(|d| d.and_utc().timestamp())
        .unwrap_or_default();
    add_growth(db, &[list.id], cutoff, &mut buckets).await?;
    Ok(buckets.into_values().collect())
}

/// Count joins/unsubscribes since `cutoff` for `list_ids` into `buckets`.
pub(crate) async fn add_growth<C: ConnectionTrait>(
    db: &C,
    list_ids: &[i32],
    cutoff: i64,
    buckets: &mut BTreeMap<chrono::NaiveDate, DailyStat>,
) -> AppResult<()> {
    if list_ids.is_empty() {
        return Ok(());
    }
    use subscribers::Column as S;
    let joins: Vec<Option<i64>> = subscribers::Entity::find()
        .select_only()
        .column(S::JoinDate)
        .filter(S::List.is_in(list_ids.iter().copied()))
        .filter(S::JoinDate.gte(cutoff))
        .into_tuple()
        .all(db)
        .await?;
    for ts in joins.into_iter().flatten() {
        if let Some(b) = day_of(ts).and_then(|d| buckets.get_mut(&d)) {
            b.subscribed += 1;
        }
    }
    let unsubs: Vec<Option<i64>> = subscribers::Entity::find()
        .select_only()
        .column(S::Timestamp)
        .filter(S::List.is_in(list_ids.iter().copied()))
        .filter(S::Unsubscribed.eq(1i16))
        .filter(S::Timestamp.gte(cutoff))
        .into_tuple()
        .all(db)
        .await?;
    for ts in unsubs.into_iter().flatten() {
        if let Some(b) = day_of(ts).and_then(|d| buckets.get_mut(&d)) {
            b.unsubscribed += 1;
        }
    }
    Ok(())
}

// ── Mutations ────────────────────────────────────────────────────────────────

pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    name: &str,
    double_opt_in: Option<bool>,
) -> AppResult<lists::Model> {
    actor.require(Scope::ListsWrite)?;
    let brand = authz::brand(db, actor, brand_id).await?;
    let name = validate_list_name(name)?;
    let opt_in = double_opt_in.unwrap_or(brand.opt_in.unwrap_or(0) == 1);
    Ok(lists::ActiveModel {
        app: Set(Some(brand_id)),
        user_id: Set(brand.user_id),
        name: Set(Some(name)),
        opt_in: Set(flag(opt_in)),
        thankyou: Set(Some(0)),
        goodbye: Set(Some(0)),
        unsubscribe_all_list: Set(Some(0)),
        unsubscribe_confirm: Set(Some(0)),
        gdpr_enabled: Set(Some(0)),
        gdpr: Set(Some(0)),
        hide: Set(Some(0)),
        custom_fields: Set(Some(String::new())),
        prev_count: Set(Some(0)),
        currently_processing: Set(Some(0)),
        total_records: Set(Some(0)),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

pub async fn update<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    input: ListUpdate,
) -> AppResult<lists::Model> {
    actor.require(Scope::ListsWrite)?;
    let row = authz::list(db, actor, id).await?;
    let mut a: lists::ActiveModel = row.into();
    a.name = Set(Some(validate_list_name(&input.name)?));
    a.opt_in = Set(flag(input.double_opt_in));
    a.subscribed_url = Set(validate_url("subscribedUrl", input.subscribed_url)?);
    a.confirm_url = Set(validate_url("confirmUrl", input.confirm_url)?);
    a.already_subscribed_url = Set(validate_url(
        "alreadySubscribedUrl",
        input.already_subscribed_url,
    )?);
    a.unsubscribed_url = Set(validate_url("unsubscribedUrl", input.unsubscribed_url)?);
    a.no_consent_url = Set(validate_url("noConsentUrl", input.no_consent_url)?);
    a.reconsent_success_url = Set(validate_url(
        "reconsentSuccessUrl",
        input.reconsent_success_url,
    )?);
    for (field, v) in [
        (
            "confirmationEmail.subject",
            &input.confirmation_email.subject,
        ),
        ("confirmationEmail.body", &input.confirmation_email.body),
        ("thankYouEmail.subject", &input.thank_you_email.subject),
        ("thankYouEmail.body", &input.thank_you_email.body),
        ("goodbyeEmail.subject", &input.goodbye_email.subject),
        ("goodbyeEmail.body", &input.goodbye_email.body),
    ] {
        if let Some(v) = v {
            crate::services::personalization::validate(field, v)?;
        }
    }
    if input.double_opt_in
        && !crate::services::list_emails::has_confirmation_link(
            input.confirmation_email.body.as_deref(),
        )
    {
        // Allowed (as before) but subscribers can't confirm: surfaced as
        // `missingConfirmationLink` on the list.
        tracing::warn!(list = id, "confirmation email has no confirmation link");
    }
    a.confirmation_subject = Set(nonempty(input.confirmation_email.subject));
    a.confirmation_email = Set(nonempty(input.confirmation_email.body));
    a.thankyou = Set(flag(input.thank_you_email.enabled));
    a.thankyou_subject = Set(nonempty(input.thank_you_email.subject));
    a.thankyou_message = Set(nonempty(input.thank_you_email.body));
    a.goodbye = Set(flag(input.goodbye_email.enabled));
    a.goodbye_subject = Set(nonempty(input.goodbye_email.subject));
    a.goodbye_message = Set(nonempty(input.goodbye_email.body));
    a.unsubscribe_all_list = Set(flag(input.unsubscribe_from_all_lists));
    a.unsubscribe_confirm = Set(flag(input.unsubscribe_confirm));
    a.gdpr_enabled = Set(flag(input.gdpr_enabled));
    a.marketing_permission = Set(nonempty(input.marketing_permission));
    a.what_to_expect = Set(nonempty(input.what_to_expect));
    Ok(a.update(db).await?)
}

/// Rename only (MCP convenience).
pub async fn rename<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    name: &str,
    double_opt_in: Option<bool>,
) -> AppResult<lists::Model> {
    actor.require(Scope::ListsWrite)?;
    let row = authz::list(db, actor, id).await?;
    let mut a: lists::ActiveModel = row.into();
    a.name = Set(Some(validate_list_name(name)?));
    if let Some(v) = double_opt_in {
        a.opt_in = Set(flag(v));
    }
    Ok(a.update(db).await?)
}

pub async fn set_hidden<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    id: i32,
    hidden: bool,
) -> AppResult<lists::Model> {
    actor.require(Scope::ListsWrite)?;
    let row = authz::list(db, actor, id).await?;
    let mut a: lists::ActiveModel = row.into();
    a.hide = Set(flag(hidden));
    Ok(a.update(db).await?)
}

/// Delete a list with its subscribers, segments, autoresponders and
/// list-scoped rules, atomically. Forms that subscribed to it are kept but
/// stop subscribing.
pub async fn delete(db: &DatabaseConnection, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::ListsWrite)?;
    authz::list(db, actor, id).await?;
    let txn = db.begin().await?;
    delete_lists_in(&txn, &[id]).await?;
    txn.commit().await?;
    Ok(())
}

/// Remove `list_ids` and everything hanging off them. Callers wrap this in
/// a transaction (list delete, brand delete).
pub(crate) async fn delete_lists_in<C: ConnectionTrait>(db: &C, list_ids: &[i32]) -> AppResult<()> {
    if list_ids.is_empty() {
        return Ok(());
    }
    let ids = || list_ids.iter().copied();
    // Segments + their conditions/members.
    let seg_ids: Vec<i32> = seg::Entity::find()
        .select_only()
        .column(seg::Column::Id)
        .filter(seg::Column::List.is_in(ids()))
        .into_tuple()
        .all(db)
        .await?;
    if !seg_ids.is_empty() {
        seg_cons::Entity::delete_many()
            .filter(seg_cons::Column::SegId.is_in(seg_ids.clone()))
            .exec(db)
            .await?;
        subscribers_seg::Entity::delete_many()
            .filter(subscribers_seg::Column::SegId.is_in(seg_ids.clone()))
            .exec(db)
            .await?;
        seg::Entity::delete_many()
            .filter(seg::Column::Id.is_in(seg_ids))
            .exec(db)
            .await?;
    }
    // Autoresponders + their emails.
    let ares_ids: Vec<i32> = ares::Entity::find()
        .select_only()
        .column(ares::Column::Id)
        .filter(ares::Column::List.is_in(ids()))
        .into_tuple()
        .all(db)
        .await?;
    if !ares_ids.is_empty() {
        ares_emails::Entity::delete_many()
            .filter(ares_emails::Column::AresId.is_in(ares_ids.clone()))
            .exec(db)
            .await?;
        rules::Entity::delete_many()
            .filter(rules::Column::AresId.is_in(ares_ids.clone()))
            .exec(db)
            .await?;
        ares::Entity::delete_many()
            .filter(ares::Column::Id.is_in(ares_ids))
            .exec(db)
            .await?;
    }
    rules::Entity::delete_many()
        .filter(rules::Column::List.is_in(ids()))
        .exec(db)
        .await?;
    zapier::Entity::delete_many()
        .filter(zapier::Column::List.is_in(ids()))
        .exec(db)
        .await?;
    skipped_emails::Entity::delete_many()
        .filter(skipped_emails::Column::List.is_in(ids()))
        .exec(db)
        .await?;
    subscribers::Entity::delete_many()
        .filter(subscribers::Column::List.is_in(ids()))
        .exec(db)
        .await?;
    crate::services::forms::detach_lists(db, list_ids).await?;
    lists::Entity::delete_many()
        .filter(lists::Column::Id.is_in(ids()))
        .exec(db)
        .await?;
    Ok(())
}

pub async fn add_custom_field<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    name: &str,
    kind: CustomFieldType,
) -> AppResult<lists::Model> {
    actor.require(Scope::ListsWrite)?;
    let row = authz::list(db, actor, list_id).await?;
    let name = validate_field_name(name)?;
    let mut fields = custom_fields_of(&row);
    if fields.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) {
        return Err(AppError::validation(
            "name",
            "A field with that name already exists",
        ));
    }
    fields.push(CustomField { name, kind });
    let mut a: lists::ActiveModel = row.into();
    a.custom_fields = Set(Some(encode_custom_fields(&fields)));
    Ok(a.update(db).await?)
}

/// Remove a field from the schema and its value from every subscriber.
pub async fn delete_custom_field(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    name: &str,
) -> AppResult<lists::Model> {
    actor.require(Scope::ListsWrite)?;
    let row = authz::list(db, actor, list_id).await?;
    let fields = custom_fields_of(&row);
    let Some(idx) = fields
        .iter()
        .position(|f| f.name.eq_ignore_ascii_case(name.trim()))
    else {
        return Err(AppError::validation("name", "No such custom field"));
    };
    let mut remaining = fields.clone();
    remaining.remove(idx);

    let txn = db.begin().await?;
    let rows: Vec<(i32, Option<String>)> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .column(subscribers::Column::CustomFields)
        .filter(subscribers::Column::List.eq(list_id))
        .filter(subscribers::Column::CustomFields.is_not_null())
        .filter(subscribers::Column::CustomFields.ne(""))
        .into_tuple()
        .all(&txn)
        .await?;
    for (sid, packed) in rows {
        let mut values = unpack_values(packed.as_deref(), &fields);
        values.remove(idx);
        subscribers::Entity::update_many()
            .col_expr(
                subscribers::Column::CustomFields,
                Expr::value(pack_values(&values)),
            )
            .filter(subscribers::Column::Id.eq(sid))
            .exec(&txn)
            .await?;
    }
    let mut a: lists::ActiveModel = row.into();
    a.custom_fields = Set(Some(encode_custom_fields(&remaining)));
    let updated = a.update(&txn).await?;
    txn.commit().await?;
    Ok(updated)
}

/// Brand of a list (for building embed URLs etc.).
pub async fn brand_of<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list: &lists::Model,
) -> AppResult<apps::Model> {
    authz::brand(db, actor, list.app.unwrap_or_default()).await
}

// ── Merge tags ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeTag {
    pub label: String,
    pub value: String,
    pub group: String,
    pub description: Option<String>,
    pub sample: Option<String>,
}

fn tag(label: &str, value: &str, group: &str, desc: &str, sample: Option<&str>) -> MergeTag {
    MergeTag {
        label: label.into(),
        value: value.into(),
        group: group.into(),
        description: Some(desc.into()),
        sample: sample.map(str::to_string),
    }
}

/// Personalization tags understood by `services::personalization::render`.
pub fn merge_tags(fields: &[CustomField]) -> Vec<MergeTag> {
    let mut v = vec![
        tag(
            "Name",
            "[Name]",
            "Subscriber",
            "Subscriber name",
            Some("Jane"),
        ),
        tag(
            "Name with fallback",
            "[Name,fallback=there]",
            "Subscriber",
            "Name, or the fallback when empty",
            Some("Jane"),
        ),
        tag(
            "Email",
            "[Email]",
            "Subscriber",
            "Subscriber email address",
            Some("jane@example.com"),
        ),
    ];
    for f in fields {
        let sample = match f.kind {
            CustomFieldType::Date => "2026-01-31",
            CustomFieldType::Text => "…",
        };
        v.push(tag(
            &f.name,
            &format!("[{}]", f.name),
            "Custom fields",
            &format!("Custom field ({})", f.kind.as_str()),
            Some(sample),
        ));
    }
    v.extend([
        tag(
            "Unsubscribe link",
            "[unsubscribe]",
            "Links",
            "URL of the unsubscribe page",
            None,
        ),
        tag(
            "Web version link",
            "[webversion]",
            "Links",
            "URL of the web version of this email",
            None,
        ),
        tag(
            "Preferences link",
            "[preferences]",
            "Links",
            "URL of the subscription preferences page",
            None,
        ),
        tag(
            "Day name",
            "[currentday]",
            "Date",
            "e.g. Monday",
            Some("Monday"),
        ),
        tag(
            "Day number",
            "[currentdaynumber]",
            "Date",
            "01–31",
            Some("07"),
        ),
        tag(
            "Month name",
            "[currentmonth]",
            "Date",
            "e.g. January",
            Some("January"),
        ),
        tag(
            "Month number",
            "[currentmonthnumber]",
            "Date",
            "01–12",
            Some("01"),
        ),
        tag("Year", "[currentyear]", "Date", "e.g. 2026", Some("2026")),
    ]);
    v
}

/// Subscribers of a list per country (`subscribers.country`; `??` when
/// unknown), most common first, at most `first` rows. One grouped query.
pub async fn locations<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    first: i32,
) -> AppResult<Vec<(String, i64)>> {
    use sea_orm::sea_query::ExprTrait;
    actor.require(Scope::ListsRead)?;
    authz::list(db, actor, list_id).await?;
    let rows: Vec<(Option<String>, i64)> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Country)
        .column_as(Expr::col(subscribers::Column::Id).count(), "n")
        .filter(subscribers::Column::List.eq(list_id))
        .group_by(subscribers::Column::Country)
        .into_tuple()
        .all(db)
        .await?;
    Ok(country_counts(rows, first.clamp(0, 300) as usize))
}

/// Normalise country codes (upper-case, `??` for empty/unknown), merge
/// duplicates and sort descending.
pub fn country_counts(rows: Vec<(Option<String>, i64)>, first: usize) -> Vec<(String, i64)> {
    let mut m: BTreeMap<String, i64> = BTreeMap::new();
    for (c, n) in rows {
        let key = c
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| c.len() == 2)
            .unwrap_or_else(|| "??".into());
        *m.entry(key).or_insert(0) += n;
    }
    let mut v: Vec<(String, i64)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(first);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn country_counts_normalise() {
        let v = country_counts(
            vec![
                (Some("us".into()), 3),
                (Some("US".into()), 2),
                (None, 1),
                (Some("".into()), 1),
                (Some("GB".into()), 2),
            ],
            2,
        );
        assert_eq!(v, vec![("US".into(), 5), ("??".into(), 2)]);
    }

    fn fields() -> Vec<CustomField> {
        parse_custom_fields("City:Text%s%Birthday:Date")
    }

    #[test]
    fn parse_and_encode_round_trip() {
        let f = fields();
        assert_eq!(f.len(), 2);
        assert_eq!(f[1].kind, CustomFieldType::Date);
        assert_eq!(encode_custom_fields(&f), "City:Text%s%Birthday:Date");
        assert!(parse_custom_fields("").is_empty());
    }

    #[test]
    fn merge_values_updates_by_name() {
        let f = fields();
        let packed = merge_values(
            &f,
            Some("Paris%s%"),
            &[("birthday".into(), Some("2000-02-03".into()))],
        )
        .unwrap();
        assert_eq!(packed, "Paris%s%949536000");
        let vals = unpack_values(Some(&packed), &f);
        assert_eq!(
            display_value(CustomFieldType::Date, &vals[1]).as_deref(),
            Some("2000-02-03")
        );
        assert_eq!(display_value(CustomFieldType::Text, ""), None);
        assert!(merge_values(&f, None, &[("nope".into(), None)]).is_err());
        assert!(merge_values(&f, None, &[("Birthday".into(), Some("soon".into()))]).is_err());
    }

    #[test]
    fn unpack_pads_missing_values() {
        let f = fields();
        assert_eq!(unpack_values(None, &f), vec!["", ""]);
        assert_eq!(unpack_values(Some("A"), &f), vec!["A", ""]);
    }

    #[test]
    fn field_name_rules() {
        assert!(validate_field_name("Email").is_err());
        assert!(validate_field_name("a:b").is_err());
        assert!(validate_field_name("  ").is_err());
        assert_eq!(validate_field_name(" City ").unwrap(), "City");
    }

    #[test]
    fn url_validation() {
        assert!(
            validate_url("x", Some("https://a.b/c".into()))
                .unwrap()
                .is_some()
        );
        assert!(validate_url("x", Some("".into())).unwrap().is_none());
        assert!(validate_url("x", Some("javascript:alert(1)".into())).is_err());
    }

    #[test]
    fn buckets_cover_window() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        let b = day_buckets(7, today);
        assert_eq!(b.len(), 7);
        assert_eq!(*b.keys().next().unwrap(), today - chrono::Duration::days(6));
        assert_eq!(*b.keys().last().unwrap(), today);
    }

    #[test]
    fn merge_tags_include_custom_fields() {
        let tags = merge_tags(&fields());
        assert!(tags.iter().any(|t| t.value == "[City]"));
        assert!(tags.iter().any(|t| t.value == "[unsubscribe]"));
    }

    #[test]
    fn like_escaping() {
        assert_eq!(like_contains("50%_"), r"%50\%\_%");
    }

    /// Thank-you and goodbye subjects hold a Liquid template of any length,
    /// such as one `{% case subscriber.locale %}` branch per language.
    #[tokio::test]
    async fn db_list_email_subjects_have_no_length_limit() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let long = format!(
            "{{% case subscriber.locale %}}{}{{% else %}}Thank you{{% endcase %}}",
            "{% when \"xx-xx\" %}Thank you for your interest".repeat(80)
        );
        assert!(long.chars().count() > 3000);
        let row = lists::ActiveModel {
            name: Set(Some("Long subjects".into())),
            thankyou_subject: Set(Some(long.clone())),
            goodbye_subject: Set(Some(long.clone())),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let read = lists::Entity::find_by_id(row.id)
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.thankyou_subject.as_deref(), Some(long.as_str()));
        assert_eq!(read.goodbye_subject.as_deref(), Some(long.as_str()));
        lists::Entity::delete_by_id(row.id).exec(&db).await.unwrap();
    }
}
