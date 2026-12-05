//! Segments service for filtering subscribers dynamically by conditions.
//!
//! Conditions live in `seg_cons` (one row per condition) and are composed by
//! `group_id` / `operator`:
//!
//! - all conditions inside one `group_id` are AND-ed
//! - groups are OR-ed together
//!
//! Built-in subscriber columns (`email`, `name`, `country`, `ip`, `referrer`,
//! `gdpr`, `timestamp`, `join_date`, `last_campaign`, `last_ares`,
//! `added_via`) are translated into a real SQL WHERE clause. Custom fields
//! are evaluated in-memory after the SQL fetch by decoding the packed
//! `subscribers.custom_fields` blob using the list's field schema.

use std::collections::BTreeMap;

use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, DatabaseConnection, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect,
};

use crate::database::entities::{lists as lists_entity, seg, seg_cons, subscribers};
use crate::services::lists::{CustomFieldType, parse_custom_fields};
use crate::utils::errors::AppResult;

#[derive(Debug, Clone, Default)]
pub struct SegmentInput {
    pub name: String,
    pub list_id: i32,
}

#[derive(Debug, Clone, Default)]
pub struct ConditionInput {
    pub group_id: i32,
    pub operator: String, // "AND" | "OR"
    pub field: String,
    pub comparison: String,
    pub val: String,
}

// ── CRUD ────────────────────────────────────────────────────────────────────

pub async fn list_for_brand(db: &DatabaseConnection, brand_id: i32) -> AppResult<Vec<seg::Model>> {
    Ok(seg::Entity::find()
        .filter(seg::Column::App.eq(brand_id))
        .order_by_asc(seg::Column::Id)
        .all(db)
        .await?)
}

/// Every segment attached to a single list.
pub async fn list_for_list(db: &DatabaseConnection, list_id: i32) -> AppResult<Vec<seg::Model>> {
    Ok(seg::Entity::find()
        .filter(seg::Column::List.eq(list_id))
        .order_by_asc(seg::Column::Id)
        .all(db)
        .await?)
}

pub async fn find(db: &DatabaseConnection, id: i32) -> AppResult<Option<seg::Model>> {
    Ok(seg::Entity::find_by_id(id).one(db).await?)
}

pub async fn create(db: &DatabaseConnection, brand_id: i32, input: SegmentInput) -> AppResult<i32> {
    let active = seg::ActiveModel {
        name: Set(Some(input.name)),
        app: Set(Some(brand_id)),
        list: Set(Some(input.list_id)),
        last_updated: Set(Some(chrono::Utc::now().timestamp().to_string())),
        ..Default::default()
    };
    Ok(active.insert(db).await?.id)
}

pub async fn delete(db: &DatabaseConnection, id: i32) -> AppResult<()> {
    seg_cons::Entity::delete_many()
        .filter(seg_cons::Column::SegId.eq(id))
        .exec(db)
        .await?;
    seg::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
}

pub async fn add_condition(
    db: &DatabaseConnection,
    seg_id: i32,
    input: ConditionInput,
) -> AppResult<i32> {
    let active = seg_cons::ActiveModel {
        seg_id: Set(Some(seg_id)),
        group_id: Set(Some(input.group_id)),
        operator: Set(Some(input.operator)),
        field: Set(Some(input.field)),
        comparison: Set(Some(input.comparison)),
        val: Set(Some(input.val)),
        ..Default::default()
    };
    Ok(active.insert(db).await?.id)
}

pub async fn list_conditions(
    db: &DatabaseConnection,
    seg_id: i32,
) -> AppResult<Vec<seg_cons::Model>> {
    Ok(seg_cons::Entity::find()
        .filter(seg_cons::Column::SegId.eq(seg_id))
        .order_by_asc(seg_cons::Column::Id)
        .all(db)
        .await?)
}

pub async fn delete_condition(db: &DatabaseConnection, id: i32) -> AppResult<()> {
    seg_cons::Entity::delete_by_id(id).exec(db).await?;
    Ok(())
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
    let num = || raw.trim().parse::<i64>().ok();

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
    match comparison {
        "is" | "equals" | "=" => a == t,
        "is_not" | "not_equals" | "!=" => a != t,
        "contains" => a.contains(&t),
        "not_contains" => !a.contains(&t),
        "starts_with" => a.starts_with(&t),
        "ends_with" => a.ends_with(&t),
        "is_empty" => actual.is_empty(),
        "is_not_empty" => !actual.is_empty(),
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
