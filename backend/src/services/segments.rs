//! Segments: saved subscriber filters on a list, built from conditions.
//!
//! Conditions live in `seg_cons` (one row per condition) and are composed by
//! `group_id`: all conditions inside one group are AND-ed, groups are OR-ed.
//!
//! Built-in subscriber columns (`email`, `name`, `country`, `ip`, `referrer`,
//! `gdpr`, `timestamp`, `join_date`, `last_campaign`, `last_ares`,
//! `added_via`) are translated into a typed SQL WHERE clause. Custom fields
//! are evaluated in memory after the SQL fetch.
//!
//! Authorized operations take the calling [`Actor`] (`lists:*` scopes); the
//! matcher ([`get_matching_subscriber_ids`]) is also used by the scheduler.

use std::collections::BTreeMap;

use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait,
    DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, QuerySelect, TransactionTrait,
};

use crate::auth::{Actor, Scope};
use crate::database::entities::{
    lists as lists_entity, seg, seg_cons, subscribers, subscribers_seg,
};
use crate::services::authz;
use crate::services::lists::{CustomField, CustomFieldType, custom_fields_of, parse_custom_fields};
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

// ── Comparisons & fields ────────────────────────────────────────────────────

/// Condition operators (stored in `seg_cons.comparison` as snake_case).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Is,
    IsNot,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    IsEmpty,
    IsNotEmpty,
    GreaterThan,
    LessThan,
}

impl Comparison {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Is => "is",
            Self::IsNot => "is_not",
            Self::Contains => "contains",
            Self::NotContains => "not_contains",
            Self::StartsWith => "starts_with",
            Self::EndsWith => "ends_with",
            Self::IsEmpty => "is_empty",
            Self::IsNotEmpty => "is_not_empty",
            Self::GreaterThan => "greater_than",
            Self::LessThan => "less_than",
        }
    }

    /// Parse stored values, including legacy spellings.
    pub fn from_db(v: &str) -> Option<Self> {
        Some(match v.trim() {
            "is" | "equals" | "=" => Self::Is,
            "is_not" | "not_equals" | "!=" => Self::IsNot,
            "contains" => Self::Contains,
            "not_contains" => Self::NotContains,
            "starts_with" => Self::StartsWith,
            "ends_with" => Self::EndsWith,
            "is_empty" => Self::IsEmpty,
            "is_not_empty" => Self::IsNotEmpty,
            "greater_than" | ">" => Self::GreaterThan,
            "less_than" | "<" => Self::LessThan,
            _ => return None,
        })
    }

    fn needs_value(self) -> bool {
        !matches!(self, Self::IsEmpty | Self::IsNotEmpty)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Number,
    Date,
}

/// A field a condition may target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentField {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    pub custom: bool,
}

const BUILTIN_FIELDS: &[(&str, &str, FieldKind)] = &[
    ("email", "Email", FieldKind::Text),
    ("name", "Name", FieldKind::Text),
    ("country", "Country", FieldKind::Text),
    ("ip", "IP address", FieldKind::Text),
    ("referrer", "Referrer", FieldKind::Text),
    ("gdpr", "GDPR consent (0/1)", FieldKind::Number),
    ("timestamp", "Last activity", FieldKind::Date),
    ("join_date", "Join date", FieldKind::Date),
    ("last_campaign", "Last campaign", FieldKind::Number),
    ("last_ares", "Last autoresponder", FieldKind::Number),
    ("added_via", "Added via", FieldKind::Number),
];

/// Built-in columns plus the list's custom fields.
pub fn available_fields(custom: &[CustomField]) -> Vec<SegmentField> {
    let mut v: Vec<SegmentField> = BUILTIN_FIELDS
        .iter()
        .map(|(k, l, kind)| SegmentField {
            key: (*k).into(),
            label: (*l).into(),
            kind: *kind,
            custom: false,
        })
        .collect();
    v.extend(custom.iter().map(|f| SegmentField {
        key: f.name.clone(),
        label: f.name.clone(),
        kind: match f.kind {
            CustomFieldType::Date => FieldKind::Date,
            CustomFieldType::Text => FieldKind::Text,
        },
        custom: true,
    }));
    v
}

/// One condition of a segment update (`group` = OR-group index).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionSpec {
    pub group: i32,
    pub field: String,
    pub comparison: Comparison,
    pub value: Option<String>,
}

/// Validate a condition against the available fields; returns the stored
/// field key and value.
pub fn validate_condition(
    fields: &[SegmentField],
    c: &ConditionSpec,
) -> AppResult<(String, String)> {
    let f = fields
        .iter()
        .find(|f| f.key.eq_ignore_ascii_case(c.field.trim()))
        .ok_or_else(|| AppError::validation("groups", format!("Unknown field {}", c.field)))?;
    let value = c.value.clone().unwrap_or_default().trim().to_string();
    if c.comparison.needs_value() && value.is_empty() {
        return Err(AppError::validation(
            "groups",
            format!("A value is required for {}", f.label),
        ));
    }
    let textual = matches!(
        c.comparison,
        Comparison::Contains
            | Comparison::NotContains
            | Comparison::StartsWith
            | Comparison::EndsWith
    );
    let ordering = matches!(c.comparison, Comparison::GreaterThan | Comparison::LessThan);
    if !f.custom && f.kind != FieldKind::Text && textual {
        return Err(AppError::validation(
            "groups",
            format!("{} can't be compared as text", f.label),
        ));
    }
    if !f.custom && f.kind == FieldKind::Text && ordering {
        return Err(AppError::validation(
            "groups",
            format!("{} can't be compared as a number", f.label),
        ));
    }
    if c.comparison.needs_value() && !textual {
        match f.kind {
            FieldKind::Number if value.parse::<i64>().is_err() => {
                return Err(AppError::validation(
                    "groups",
                    format!("{} needs a number", f.label),
                ));
            }
            FieldKind::Date if parse_number_or_date(&value).is_none() => {
                return Err(AppError::validation(
                    "groups",
                    format!("{} needs a date (YYYY-MM-DD)", f.label),
                ));
            }
            _ => {}
        }
    }
    Ok((f.key.clone(), value))
}

/// Integers as-is; `YYYY-MM-DD` dates as the Unix timestamp of midnight UTC.
fn parse_number_or_date(v: &str) -> Option<i64> {
    let v = v.trim();
    v.parse::<i64>().ok().or_else(|| {
        chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
            .ok()?
            .and_hms_opt(0, 0, 0)
            .map(|d| d.and_utc().timestamp())
    })
}

// ── Authorized operations ───────────────────────────────────────────────────

pub async fn list_for_brand<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<seg::Model>> {
    actor.require(Scope::SegmentsRead)?;
    authz::brand(db, actor, brand_id).await?;
    let select = seg::Entity::find()
        .filter(seg::Column::App.eq(brand_id))
        .order_by_asc(seg::Column::Id);
    pagination::fetch(db, select, page).await
}

pub async fn list_for_list<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    page: PageRequest,
) -> AppResult<Page<seg::Model>> {
    actor.require(Scope::SegmentsRead)?;
    authz::list(db, actor, list_id).await?;
    let select = seg::Entity::find()
        .filter(seg::Column::List.eq(list_id))
        .order_by_asc(seg::Column::Id);
    pagination::fetch(db, select, page).await
}

pub async fn get<C: ConnectionTrait>(db: &C, actor: &Actor, id: i32) -> AppResult<seg::Model> {
    actor.require(Scope::SegmentsRead)?;
    authz::segment(db, actor, id).await
}

fn validate_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(AppError::validation("name", "Segment name is required"));
    }
    if n.len() > 200 {
        return Err(AppError::validation("name", "Segment name is too long"));
    }
    Ok(n.to_string())
}

fn now_str() -> String {
    chrono::Utc::now().timestamp().to_string()
}

/// Create an empty segment on a list.
pub async fn create<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    list_id: i32,
    name: &str,
) -> AppResult<seg::Model> {
    actor.require(Scope::SegmentsWrite)?;
    let list = authz::list(db, actor, list_id).await?;
    Ok(seg::ActiveModel {
        name: Set(Some(validate_name(name)?)),
        app: Set(list.app),
        list: Set(Some(list_id)),
        last_updated: Set(Some(now_str())),
        ..Default::default()
    }
    .insert(db)
    .await?)
}

async fn segment_list<C: ConnectionTrait>(
    db: &C,
    s: &seg::Model,
) -> AppResult<Option<lists_entity::Model>> {
    match s.list {
        Some(id) => Ok(lists_entity::Entity::find_by_id(id).one(db).await?),
        None => Ok(None),
    }
}

/// Fields usable in conditions of segment `s`.
pub async fn fields_for<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    s: &seg::Model,
) -> AppResult<Vec<SegmentField>> {
    actor.require(Scope::SegmentsRead)?;
    let custom = segment_list(db, s)
        .await?
        .map(|l| custom_fields_of(&l))
        .unwrap_or_default();
    Ok(available_fields(&custom))
}

/// Rename the segment and replace all of its conditions atomically.
pub async fn update(
    db: &DatabaseConnection,
    actor: &Actor,
    id: i32,
    name: &str,
    conditions: Vec<ConditionSpec>,
) -> AppResult<seg::Model> {
    actor.require(Scope::SegmentsWrite)?;
    let s = authz::segment(db, actor, id).await?;
    let name = validate_name(name)?;
    let fields = fields_for(db, actor, &s).await?;
    if conditions.len() > 200 {
        return Err(AppError::validation("groups", "Too many conditions"));
    }
    let mut rows = Vec::with_capacity(conditions.len());
    for c in &conditions {
        let (field, value) = validate_condition(&fields, c)?;
        rows.push(seg_cons::ActiveModel {
            seg_id: Set(Some(id)),
            group_id: Set(Some(c.group)),
            operator: Set(Some("AND".into())),
            field: Set(Some(field)),
            comparison: Set(Some(c.comparison.as_db().into())),
            val: Set(Some(value)),
            ..Default::default()
        });
    }
    let txn = db.begin().await?;
    seg_cons::Entity::delete_many()
        .filter(seg_cons::Column::SegId.eq(id))
        .exec(&txn)
        .await?;
    if !rows.is_empty() {
        seg_cons::Entity::insert_many(rows).exec(&txn).await?;
    }
    let mut a: seg::ActiveModel = s.into();
    a.name = Set(Some(name));
    a.last_updated = Set(Some(now_str()));
    let updated = a.update(&txn).await?;
    txn.commit().await?;
    Ok(updated)
}

/// Append one condition (MCP).
pub async fn add_condition<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    segment_id: i32,
    spec: ConditionSpec,
) -> AppResult<seg_cons::Model> {
    actor.require(Scope::SegmentsWrite)?;
    let s = authz::segment(db, actor, segment_id).await?;
    let fields = fields_for(db, actor, &s).await?;
    let (field, value) = validate_condition(&fields, &spec)?;
    let row = seg_cons::ActiveModel {
        seg_id: Set(Some(segment_id)),
        group_id: Set(Some(spec.group)),
        operator: Set(Some("AND".into())),
        field: Set(Some(field)),
        comparison: Set(Some(spec.comparison.as_db().into())),
        val: Set(Some(value)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    touch(db, segment_id).await?;
    Ok(row)
}

/// Remove one condition (MCP).
pub async fn delete_condition<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    condition_id: i32,
) -> AppResult<()> {
    actor.require(Scope::SegmentsWrite)?;
    let (c, s) = authz::segment_condition(db, actor, condition_id).await?;
    seg_cons::Entity::delete_by_id(c.id).exec(db).await?;
    touch(db, s.id).await
}

async fn touch<C: ConnectionTrait>(db: &C, segment_id: i32) -> AppResult<()> {
    seg::Entity::update_many()
        .col_expr(seg::Column::LastUpdated, Expr::value(now_str()))
        .filter(seg::Column::Id.eq(segment_id))
        .exec(db)
        .await?;
    Ok(())
}

pub async fn conditions<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    segment_id: i32,
    page: PageRequest,
) -> AppResult<Page<seg_cons::Model>> {
    actor.require(Scope::SegmentsRead)?;
    authz::segment(db, actor, segment_id).await?;
    let select = seg_cons::Entity::find()
        .filter(seg_cons::Column::SegId.eq(segment_id))
        .order_by_asc(seg_cons::Column::GroupId)
        .order_by_asc(seg_cons::Column::Id);
    pagination::fetch(db, select, page).await
}

/// Delete a segment with its conditions and cached members.
pub async fn delete(db: &DatabaseConnection, actor: &Actor, id: i32) -> AppResult<()> {
    actor.require(Scope::SegmentsWrite)?;
    authz::segment(db, actor, id).await?;
    let txn = db.begin().await?;
    seg_cons::Entity::delete_many()
        .filter(seg_cons::Column::SegId.eq(id))
        .exec(&txn)
        .await?;
    subscribers_seg::Entity::delete_many()
        .filter(subscribers_seg::Column::SegId.eq(id))
        .exec(&txn)
        .await?;
    seg::Entity::delete_by_id(id).exec(&txn).await?;
    txn.commit().await?;
    Ok(())
}

/// Live count of matching subscribers.
pub async fn subscriber_count(
    db: &DatabaseConnection,
    actor: &Actor,
    s: &seg::Model,
) -> AppResult<i64> {
    actor.require(Scope::SegmentsRead)?;
    let Some(list_id) = s.list else { return Ok(0) };
    Ok(get_matching_subscriber_ids(db, s.id, list_id).await?.len() as i64)
}

/// Matching subscribers of a segment (paginated).
pub async fn members(
    db: &DatabaseConnection,
    actor: &Actor,
    segment_id: i32,
    page: PageRequest,
) -> AppResult<Page<subscribers::Model>> {
    // Subscriber data, not just the segment definition.
    actor.require(Scope::SubscribersRead)?;
    let s = get(db, actor, segment_id).await?;
    let Some(list_id) = s.list else {
        return Ok(Page::from_vec(Vec::new(), page));
    };
    let ids = get_matching_subscriber_ids(db, s.id, list_id).await?;
    let total = ids.len() as u64;
    let window: Vec<i32> = ids
        .into_iter()
        .skip(page.offset as usize)
        .take(page.limit as usize)
        .collect();
    let items = if window.is_empty() {
        Vec::new()
    } else {
        subscribers::Entity::find()
            .filter(subscribers::Column::Id.is_in(window))
            .order_by_asc(subscribers::Column::Id)
            .all(db)
            .await?
    };
    Ok(Page {
        items,
        total,
        offset: page.offset,
    })
}

/// Every matching subscriber of a segment as CSV.
pub async fn export_members_csv(
    db: &DatabaseConnection,
    actor: &Actor,
    segment_id: i32,
) -> AppResult<(seg::Model, Vec<u8>)> {
    actor.require(Scope::SubscribersRead)?;
    let s = get(db, actor, segment_id).await?;
    let Some(list) = segment_list(db, &s).await? else {
        return Ok((s, crate::services::subscribers::rows_to_csv(&[], &[])?));
    };
    let ids = get_matching_subscriber_ids(db, s.id, list.id).await?;
    let mut rows = Vec::with_capacity(ids.len());
    for chunk in ids.chunks(5_000) {
        rows.extend(
            subscribers::Entity::find()
                .filter(subscribers::Column::Id.is_in(chunk.iter().copied()))
                .order_by_asc(subscribers::Column::Id)
                .all(db)
                .await?,
        );
    }
    let csv = crate::services::subscribers::rows_to_csv(&rows, &custom_fields_of(&list))?;
    Ok((s, csv))
}

// ── Unauthorized helpers (scheduler / campaigns) ────────────────────────────

pub async fn find(db: &DatabaseConnection, id: i32) -> AppResult<Option<seg::Model>> {
    Ok(seg::Entity::find_by_id(id).one(db).await?)
}

pub async fn list_conditions<C: ConnectionTrait>(
    db: &C,
    seg_id: i32,
) -> AppResult<Vec<seg_cons::Model>> {
    Ok(seg_cons::Entity::find()
        .filter(seg_cons::Column::SegId.eq(seg_id))
        .order_by_asc(seg_cons::Column::Id)
        .all(db)
        .await?)
}

// ── Matching ────────────────────────────────────────────────────────────────

/// Resolve subscriber ids that match `seg_id`, restricted to `list_id`.
///
/// Empty segments (no conditions) match every confirmed/active subscriber on
/// the list.
pub async fn get_matching_subscriber_ids(
    db: &DatabaseConnection,
    seg_id: i32,
    list_id: i32,
) -> AppResult<Vec<i32>> {
    let conditions = list_conditions(db, seg_id).await?;

    // Bucket by group_id.
    let mut groups: BTreeMap<i32, Vec<seg_cons::Model>> = BTreeMap::new();
    for c in conditions {
        groups.entry(c.group_id.unwrap_or(0)).or_default().push(c);
    }

    // Each group → AND of its builtin conditions; groups → OR'ed together.
    // Custom-field conditions are evaluated in memory afterwards.
    let mut groups_cond = Condition::any();
    let mut group_custom: Vec<Vec<seg_cons::Model>> = Vec::new();
    let has_groups = !groups.is_empty();
    for (_, conds) in groups {
        let mut all = Condition::all();
        let mut customs = Vec::new();
        for c in conds {
            match builtin_condition(&c) {
                Some(expr) => all = all.add(expr),
                None => customs.push(c),
            }
        }
        // An empty `Condition::all()` renders as TRUE, matching the old
        // behaviour for groups made only of custom-field conditions.
        groups_cond = groups_cond.add(all);
        group_custom.push(customs);
    }

    let mut query = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .column(subscribers::Column::CustomFields)
        .filter(subscribers::Column::List.eq(list_id))
        .filter(subscribers::Column::Unsubscribed.eq(0))
        .filter(subscribers::Column::Bounced.eq(0))
        .filter(subscribers::Column::Complaint.eq(0))
        .filter(subscribers::Column::Confirmed.eq(1))
        .order_by_asc(subscribers::Column::Id);
    if has_groups {
        query = query.filter(groups_cond);
    }
    let need_custom = group_custom.iter().any(|g| !g.is_empty());
    let rows: Vec<(i32, Option<String>)> = query.into_tuple().all(db).await?;

    if !need_custom {
        return Ok(rows.into_iter().map(|(id, _)| id).collect());
    }

    // In-memory filter for groups with custom-field conditions.
    let list_custom_fields: String = lists_entity::Entity::find_by_id(list_id)
        .one(db)
        .await?
        .and_then(|l| l.custom_fields)
        .unwrap_or_default();
    let cf_meta = parse_custom_fields(&list_custom_fields);
    let cf_index: BTreeMap<String, (usize, CustomFieldType)> = cf_meta
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.to_ascii_lowercase(), (i, f.kind)))
        .collect();

    let mut out = Vec::new();
    for (id, cf) in rows {
        let cf = cf.unwrap_or_default();
        let values: Vec<&str> = cf.split("%s%").collect();

        // Row passes if ANY group's custom conditions all hold (mirrors the
        // OR-of-groups SQL combination). Groups with zero custom conditions
        // already passed the SQL filter.
        let mut any_match = false;
        for group in &group_custom {
            if group.is_empty() {
                any_match = true;
                break;
            }
            let mut all_hold = true;
            for cond in group {
                let field = cond.field.as_deref().unwrap_or("");
                let comparison = cond.comparison.as_deref().unwrap_or("");
                let target = cond.val.as_deref().unwrap_or("");
                let key = field.to_ascii_lowercase();
                let actual = cf_index
                    .get(&key)
                    .and_then(|(idx, _)| values.get(*idx).copied())
                    .unwrap_or("");
                if !text_compare(actual, comparison, target) {
                    all_hold = false;
                    break;
                }
            }
            if all_hold {
                any_match = true;
                break;
            }
        }
        if any_match {
            out.push(id);
        }
    }
    Ok(out)
}

// ── Condition translation ───────────────────────────────────────────────────

/// Whether a builtin column holds text or an integer. Comparisons are typed
/// accordingly so Postgres never sees `integer = text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColKind {
    Text,
    Int,
}

/// Whitelisted builtin subscriber columns a segment condition may target.
fn builtin_column(field: &str) -> Option<(subscribers::Column, ColKind)> {
    use subscribers::Column as C;
    Some(match field {
        "email" => (C::Email, ColKind::Text),
        "name" => (C::Name, ColKind::Text),
        "country" => (C::Country, ColKind::Text),
        "ip" => (C::Ip, ColKind::Text),
        "referrer" => (C::Referrer, ColKind::Text),
        "gdpr" => (C::Gdpr, ColKind::Int),
        "timestamp" => (C::Timestamp, ColKind::Int),
        "join_date" => (C::JoinDate, ColKind::Int),
        "last_campaign" => (C::LastCampaign, ColKind::Int),
        "last_ares" => (C::LastAres, ColKind::Int),
        "added_via" => (C::AddedVia, ColKind::Int),
        _ => return None,
    })
}

/// Translate one condition on a builtin column into a typed expression.
/// Returns `None` for custom fields (evaluated in memory) and for
/// unsupported/ill-typed comparisons, which are ignored as before.
fn builtin_condition(c: &seg_cons::Model) -> Option<Expr> {
    // Scoped: ExprTrait's `contains`/`like` would shadow str methods elsewhere.
    use sea_orm::sea_query::{ExprTrait, extension::postgres::PgExpr};
    let field = c.field.as_deref().unwrap_or("").to_ascii_lowercase();
    let comparison = c.comparison.as_deref().unwrap_or("");
    let raw = c.val.as_deref().unwrap_or("");
    let (column, kind) = builtin_column(&field)?;
    let col = Expr::col((subscribers::Entity, column));
    let num = || parse_number_or_date(raw);

    Some(match (comparison, kind) {
        ("is" | "equals" | "=", ColKind::Text) => col.eq(raw),
        ("is" | "equals" | "=", ColKind::Int) => col.eq(num()?),
        ("is_not" | "not_equals" | "!=", ColKind::Text) => col.ne(raw),
        ("is_not" | "not_equals" | "!=", ColKind::Int) => col.ne(num()?),
        ("contains", ColKind::Text) => col.ilike(like_pattern(raw, true, true)),
        ("not_contains", ColKind::Text) => col.not_ilike(like_pattern(raw, true, true)),
        ("starts_with", ColKind::Text) => col.ilike(like_pattern(raw, false, true)),
        ("ends_with", ColKind::Text) => col.ilike(like_pattern(raw, true, false)),
        ("is_empty", ColKind::Text) => col.clone().is_null().or(col.eq("")),
        ("is_empty", ColKind::Int) => col.is_null(),
        ("is_not_empty", ColKind::Text) => col.clone().is_not_null().and(col.ne("")),
        ("is_not_empty", ColKind::Int) => col.is_not_null(),
        ("greater_than" | ">", ColKind::Int) => col.gt(num()?),
        ("less_than" | "<", ColKind::Int) => col.lt(num()?),
        _ => return None,
    })
}

/// Build an ILIKE pattern, escaping user-supplied `%`, `_` and `\` so they
/// match literally.
fn like_pattern(val: &str, leading: bool, trailing: bool) -> String {
    let escaped = val
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!(
        "{}{escaped}{}",
        if leading { "%" } else { "" },
        if trailing { "%" } else { "" }
    )
}

fn text_compare(actual: &str, comparison: &str, target: &str) -> bool {
    let a = actual.to_ascii_lowercase();
    let t = target.to_ascii_lowercase();
    // Date custom fields are stored as epochs but compared against ISO dates.
    let same = || match (parse_number_or_date(actual), parse_number_or_date(target)) {
        (Some(x), Some(y)) => x == y,
        _ => a == t,
    };
    match comparison {
        "is" | "equals" | "=" => same(),
        "is_not" | "not_equals" | "!=" => !same(),
        "contains" => a.contains(&t),
        "not_contains" => !a.contains(&t),
        "starts_with" => a.starts_with(&t),
        "ends_with" => a.ends_with(&t),
        "is_empty" => actual.is_empty(),
        "is_not_empty" => !actual.is_empty(),
        "greater_than" | ">" | "less_than" | "<" => {
            if actual.is_empty() {
                return false;
            }
            let ord = match (parse_number_or_date(actual), parse_number_or_date(target)) {
                (Some(x), Some(y)) => x.cmp(&y),
                _ => a.cmp(&t),
            };
            if matches!(comparison, "greater_than" | ">") {
                ord.is_gt()
            } else {
                ord.is_lt()
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_compare_equality_case_insensitive() {
        assert!(text_compare("Foo", "is", "FOO"));
        assert!(text_compare("foo", "equals", "foo"));
        assert!(text_compare("foo", "=", "foo"));
        assert!(!text_compare("foo", "is", "bar"));
    }

    #[test]
    fn text_compare_inequality() {
        assert!(text_compare("foo", "is_not", "bar"));
        assert!(text_compare("foo", "not_equals", "bar"));
        assert!(text_compare("foo", "!=", "bar"));
        assert!(!text_compare("foo", "is_not", "foo"));
    }

    #[test]
    fn text_compare_substring_ops() {
        assert!(text_compare("Hello, World", "contains", "world"));
        assert!(!text_compare("Hello", "contains", "world"));
        assert!(text_compare("Hello", "not_contains", "world"));
        assert!(text_compare("Hello", "starts_with", "he"));
        assert!(text_compare("Hello", "ends_with", "LO"));
        assert!(!text_compare("Hello", "starts_with", "lo"));
    }

    #[test]
    fn text_compare_empty_checks_use_raw_value() {
        assert!(text_compare("", "is_empty", ""));
        assert!(!text_compare(" ", "is_empty", ""));
        assert!(text_compare("x", "is_not_empty", ""));
        assert!(!text_compare("", "is_not_empty", ""));
    }

    #[test]
    fn text_compare_unknown_operator_is_false() {
        assert!(!text_compare("foo", "wat", "foo"));
    }

    #[test]
    fn text_compare_dates_and_ordering() {
        // 2000-01-02 stored as an epoch.
        assert!(text_compare("946771200", "is", "2000-01-02"));
        assert!(text_compare("946771200", "greater_than", "2000-01-01"));
        assert!(text_compare("5", "less_than", "10"));
        assert!(!text_compare("", "greater_than", "1"));
    }

    #[test]
    fn comparison_round_trip() {
        for c in [
            Comparison::Is,
            Comparison::IsNot,
            Comparison::Contains,
            Comparison::NotContains,
            Comparison::StartsWith,
            Comparison::EndsWith,
            Comparison::IsEmpty,
            Comparison::IsNotEmpty,
            Comparison::GreaterThan,
            Comparison::LessThan,
        ] {
            assert_eq!(Comparison::from_db(c.as_db()), Some(c));
        }
        assert_eq!(Comparison::from_db(">"), Some(Comparison::GreaterThan));
        assert_eq!(Comparison::from_db("wat"), None);
    }

    fn spec(field: &str, comparison: Comparison, value: Option<&str>) -> ConditionSpec {
        ConditionSpec {
            group: 0,
            field: field.into(),
            comparison,
            value: value.map(str::to_string),
        }
    }

    #[test]
    fn condition_validation() {
        let fields = available_fields(&parse_custom_fields("Plan:Text%s%Renewal:Date"));
        assert!(
            validate_condition(&fields, &spec("EMAIL", Comparison::Contains, Some("x"))).is_ok()
        );
        assert_eq!(
            validate_condition(&fields, &spec("plan", Comparison::Is, Some("pro")))
                .unwrap()
                .0,
            "Plan"
        );
        assert!(validate_condition(&fields, &spec("nope", Comparison::Is, Some("x"))).is_err());
        assert!(validate_condition(&fields, &spec("email", Comparison::Is, None)).is_err());
        assert!(validate_condition(&fields, &spec("email", Comparison::IsEmpty, None)).is_ok());
        assert!(
            validate_condition(&fields, &spec("gdpr", Comparison::Contains, Some("1"))).is_err()
        );
        assert!(
            validate_condition(&fields, &spec("name", Comparison::GreaterThan, Some("1"))).is_err()
        );
        assert!(validate_condition(&fields, &spec("gdpr", Comparison::Is, Some("yes"))).is_err());
        assert!(
            validate_condition(
                &fields,
                &spec("join_date", Comparison::GreaterThan, Some("2024-01-01"))
            )
            .is_ok()
        );
        assert!(
            validate_condition(
                &fields,
                &spec("Renewal", Comparison::LessThan, Some("soon"))
            )
            .is_err()
        );
    }

    #[test]
    fn date_values_bind_as_epochs() {
        let s = sql("join_date", "greater_than", "2000-01-02").unwrap();
        assert!(s.contains("> 946771200"), "{s}");
    }

    fn cond(field: &str, comparison: &str, val: &str) -> seg_cons::Model {
        seg_cons::Model {
            id: 1,
            seg_id: Some(1),
            group_id: Some(0),
            operator: Some("AND".into()),
            field: Some(field.into()),
            comparison: Some(comparison.into()),
            val: Some(val.into()),
        }
    }

    fn sql(field: &str, comparison: &str, val: &str) -> Option<String> {
        use sea_orm::sea_query::{PostgresQueryBuilder, Query};
        let e = builtin_condition(&cond(field, comparison, val))?;
        Some(
            Query::select()
                .column(subscribers::Column::Id)
                .from(subscribers::Entity)
                .and_where(e)
                .to_string(PostgresQueryBuilder),
        )
    }

    #[test]
    fn text_equality_binds_string() {
        let s = sql("email", "is", "a@b.c").unwrap();
        assert!(s.contains(r#""subscribers"."email" = 'a@b.c'"#), "{s}");
    }

    #[test]
    fn int_equality_binds_number() {
        let s = sql("gdpr", "=", "1").unwrap();
        assert!(s.contains(r#""subscribers"."gdpr" = 1"#), "{s}");
        assert!(sql("gdpr", "=", "yes").is_none());
    }

    #[test]
    fn contains_uses_escaped_ilike() {
        let s = sql("name", "contains", "50%_off").unwrap();
        assert!(s.contains("ILIKE"), "{s}");
        assert!(s.contains(r"50\\%\\_off"), "{s}");
        let s = sql("name", "starts_with", "jo").unwrap();
        assert!(s.contains("'jo%'"), "{s}");
        let s = sql("name", "ends_with", "jo").unwrap();
        assert!(s.contains("'%jo'"), "{s}");
    }

    #[test]
    fn numeric_comparisons() {
        assert!(sql("timestamp", ">", "100").unwrap().contains("> 100"));
        assert!(
            sql("last_campaign", "less_than", "7")
                .unwrap()
                .contains("< 7")
        );
        assert!(sql("email", ">", "1").is_none());
    }

    #[test]
    fn empty_checks_per_kind() {
        let s = sql("country", "is_empty", "").unwrap();
        assert!(s.contains("IS NULL") && s.contains("= ''"), "{s}");
        let s = sql("join_date", "is_empty", "").unwrap();
        assert!(s.contains("IS NULL") && !s.contains("''"), "{s}");
    }

    #[test]
    fn unknown_field_or_operator_is_ignored() {
        assert!(sql("favourite_colour", "is", "red").is_none());
        assert!(sql("email", "wat", "x").is_none());
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;
    use crate::auth::{ActorKind, BrandScope, ScopeSet};
    use crate::utils::errors::AppError;

    fn actor(scopes: &[Scope]) -> Actor {
        Actor {
            user_id: 1,
            owner_id: 1,
            kind: ActorKind::ApiKey,
            scope: BrandScope::Owned,
            scopes: scopes.iter().copied().collect::<ScopeSet>(),
            account_owner: true,
        }
    }

    /// Segment members are subscriber data: `segments:read` alone isn't
    /// enough (checked before any database access).
    #[tokio::test]
    async fn members_need_subscribers_read() {
        let db = DatabaseConnection::default();
        let a = actor(&[Scope::SegmentsRead]);
        assert!(matches!(
            members(&db, &a, 1, PageRequest::all()).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            export_members_csv(&db, &a, 1).await,
            Err(AppError::Forbidden)
        ));
        let a = actor(&[Scope::SubscribersRead, Scope::SubscribersWrite]);
        assert!(matches!(
            crate::services::subscribers::cancel_import(&db, &actor(&[Scope::SubscribersRead]), 1)
                .await,
            Err(AppError::Forbidden)
        ));
        // With the scope, it gets past the check (and fails on the DB).
        assert!(!matches!(
            crate::services::subscribers::cancel_import(&db, &a, 1).await,
            Err(AppError::Forbidden)
        ));
    }
}
