//! Global search for the command palette (`⌘K`).
//!
//! Searches brand, list, campaign, template and segment names, plus
//! subscriber emails, across every brand the [`Actor`] can see. Each kind is
//! only searched when the actor's sub-user restriction allows its
//! scope (`lists:read`, `segments:read`, `subscribers:read`, `campaigns:read`,
//! `templates:read`). Matching is a case-insensitive `ILIKE` with the user's `%`, `_`
//! and `\` escaped, so they match literally. Results are ranked exact match,
//! then prefix match, then substring match, and capped.

use std::collections::HashMap;

use sea_orm::sea_query::{Expr, Query};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::auth::{Actor, Scope};
use crate::database::entities::{apps, campaigns, lists, seg, subscribers, template};
use crate::services::authz;
use crate::utils::errors::AppResult;

/// Upper bound on hits returned by one search.
pub const MAX_HITS: u64 = 50;
/// Longest query accepted (longer input is truncated).
const MAX_QUERY_CHARS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HitKind {
    Brand,
    List,
    Campaign,
    Template,
    Segment,
    Subscriber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub kind: HitKind,
    /// Raw row id of the hit (encoded per `kind` by the API layer).
    pub id: i32,
    pub title: String,
    pub subtitle: Option<String>,
    pub brand_id: i32,
    /// For subscriber hits: the list the row belongs to.
    pub list_id: Option<i32>,
}

/// Build an `ILIKE` pattern, escaping `\`, `%` and `_` in `val` so they
/// match literally. `leading`/`trailing` add the `%` wildcards.
pub fn like_pattern(val: &str, leading: bool, trailing: bool) -> String {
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

/// `ILIKE '%q%'` on `col` (escaped).
pub fn contains_ci<T: sea_orm::sea_query::IntoColumnRef>(col: T, q: &str) -> Expr {
    // Scoped: ExprTrait's `contains` would shadow `str::contains` elsewhere.
    use sea_orm::sea_query::extension::postgres::PgExpr;
    Expr::col(col).ilike(like_pattern(q, true, true))
}

/// Trimmed, length-capped query, or `None` when blank.
pub fn normalize_query(q: &str) -> Option<String> {
    let q = q.trim();
    if q.is_empty() {
        return None;
    }
    Some(q.chars().take(MAX_QUERY_CHARS).collect())
}

/// 0 = exact, 1 = prefix, 2 = substring/other (case-insensitive).
pub fn rank(title: &str, q: &str) -> u8 {
    let t = title.to_lowercase();
    let q = q.to_lowercase();
    if t == q {
        0
    } else if t.starts_with(&q) {
        1
    } else {
        2
    }
}

/// Order hits by match quality, then kind, then title; keep `limit`.
pub fn rank_and_cap(mut hits: Vec<Hit>, q: &str, limit: usize) -> Vec<Hit> {
    hits.sort_by(|a, b| {
        rank(&a.title, q)
            .cmp(&rank(&b.title, q))
            .then(a.kind.cmp(&b.kind))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    hits.truncate(limit);
    hits
}

/// Search everything `actor` can see. `limit` is clamped to `1..=MAX_HITS`.
pub async fn search<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    query: &str,
    limit: u64,
) -> AppResult<Vec<Hit>> {
    use sea_orm::sea_query::{ExprTrait, extension::postgres::PgExpr};
    let Some(q) = normalize_query(query) else {
        return Ok(Vec::new());
    };
    let limit = limit.clamp(1, MAX_HITS);

    // Every visible brand (id → name), used both for scoping and subtitles.
    let brands: HashMap<i32, String> = apps::Entity::find()
        .filter(authz::brand_condition(actor))
        .select_only()
        .column(apps::Column::Id)
        .column(apps::Column::AppName)
        .into_tuple::<(i32, Option<String>)>()
        .all(db)
        .await?
        .into_iter()
        .map(|(id, name)| (id, name.unwrap_or_default()))
        .collect();
    if brands.is_empty() {
        return Ok(Vec::new());
    }
    let brand_ids: Vec<i32> = brands.keys().copied().collect();
    let brand_name = |id: Option<i32>| id.and_then(|i| brands.get(&i).cloned());
    let mut hits = Vec::new();

    let brand_rows = apps::Entity::find()
        .filter(authz::brand_condition(actor))
        .filter(contains_ci((apps::Entity, apps::Column::AppName), &q))
        .order_by_asc(apps::Column::AppName)
        .limit(limit)
        .all(db)
        .await?;
    hits.extend(brand_rows.into_iter().map(|b| Hit {
        kind: HitKind::Brand,
        id: b.id,
        title: b.app_name.unwrap_or_default(),
        subtitle: b.from_email,
        brand_id: b.id,
        list_id: None,
    }));

    if actor.can(Scope::ListsRead) {
        let rows = lists::Entity::find()
            .filter(lists::Column::App.is_in(brand_ids.clone()))
            .filter(contains_ci((lists::Entity, lists::Column::Name), &q))
            .order_by_asc(lists::Column::Name)
            .limit(limit)
            .all(db)
            .await?;
        hits.extend(rows.into_iter().map(|l| Hit {
            kind: HitKind::List,
            id: l.id,
            title: l.name.unwrap_or_default(),
            subtitle: brand_name(l.app),
            brand_id: l.app.unwrap_or_default(),
            list_id: None,
        }));
    }

    if actor.can(Scope::SegmentsRead) {
        let rows = seg::Entity::find()
            .filter(seg::Column::App.is_in(brand_ids.clone()))
            .filter(contains_ci((seg::Entity, seg::Column::Name), &q))
            .order_by_asc(seg::Column::Name)
            .limit(limit)
            .all(db)
            .await?;
        hits.extend(rows.into_iter().map(|s| Hit {
            kind: HitKind::Segment,
            id: s.id,
            title: s.name.unwrap_or_default(),
            subtitle: brand_name(s.app),
            brand_id: s.app.unwrap_or_default(),
            list_id: None,
        }));
    }

    if actor.can(Scope::SubscribersRead) {
        // Subscribers: prefix match on the email (index-friendly on large
        // tables), restricted to lists of visible brands.
        let list_ids = Query::select()
            .column(lists::Column::Id)
            .from(lists::Entity)
            .and_where(Expr::col(lists::Column::App).is_in(brand_ids.clone()))
            .to_owned();
        let rows = subscribers::Entity::find()
            .filter(
                Expr::col((subscribers::Entity, subscribers::Column::List)).in_subquery(list_ids),
            )
            .filter(
                Expr::col((subscribers::Entity, subscribers::Column::Email))
                    .ilike(like_pattern(&q, false, true)),
            )
            .order_by_asc(subscribers::Column::Email)
            .limit(limit)
            .all(db)
            .await?;
        let sub_list_ids: Vec<i32> = rows.iter().filter_map(|s| s.list).collect();
        let list_meta: HashMap<i32, (Option<i32>, Option<String>)> = if sub_list_ids.is_empty() {
            HashMap::new()
        } else {
            lists::Entity::find()
                .filter(lists::Column::Id.is_in(sub_list_ids))
                .all(db)
                .await?
                .into_iter()
                .map(|l| (l.id, (l.app, l.name)))
                .collect()
        };
        hits.extend(rows.into_iter().filter_map(|s| {
            let list_id = s.list?;
            let (app, list_name) = list_meta.get(&list_id)?.clone();
            Some(Hit {
                kind: HitKind::Subscriber,
                id: s.id,
                title: s.email.unwrap_or_default(),
                subtitle: list_name.or(s.name),
                brand_id: app?,
                list_id: Some(list_id),
            })
        }));
    }

    if actor.can(Scope::CampaignsRead) {
        let rows = campaigns::Entity::find()
            .filter(campaigns::Column::App.is_in(brand_ids.clone()))
            .filter(
                Condition::any()
                    .add(contains_ci(
                        (campaigns::Entity, campaigns::Column::Title),
                        &q,
                    ))
                    .add(contains_ci(
                        (campaigns::Entity, campaigns::Column::Subject),
                        &q,
                    )),
            )
            .order_by_desc(campaigns::Column::Id)
            .limit(limit)
            .all(db)
            .await?;
        hits.extend(rows.into_iter().map(|c| {
            Hit {
                kind: HitKind::Campaign,
                id: c.id,
                title: c
                    .title
                    .filter(|t| !t.is_empty())
                    .or(c.subject.clone())
                    .unwrap_or_default(),
                subtitle: brand_name(c.app),
                brand_id: c.app.unwrap_or_default(),
                list_id: None,
            }
        }));
    }

    if actor.can(Scope::TemplatesRead) {
        let rows = template::Entity::find()
            .filter(template::Column::App.is_in(brand_ids.clone()))
            .filter(contains_ci(
                (template::Entity, template::Column::TemplateName),
                &q,
            ))
            .order_by_asc(template::Column::TemplateName)
            .limit(limit)
            .all(db)
            .await?;
        hits.extend(rows.into_iter().map(|t| Hit {
            kind: HitKind::Template,
            id: t.id,
            title: t.template_name.unwrap_or_default(),
            subtitle: brand_name(t.app),
            brand_id: t.app.unwrap_or_default(),
            list_id: None,
        }));
    }

    Ok(rank_and_cap(hits, &q, limit as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{DbBackend, QueryTrait};

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("50%_off", true, true), r"%50\%\_off%");
        assert_eq!(like_pattern(r"a\b", false, true), r"a\\b%");
        assert_eq!(like_pattern("plain", false, false), "plain");
    }

    #[test]
    fn contains_builds_escaped_ilike() {
        let sql = lists::Entity::find()
            .filter(contains_ci((lists::Entity, lists::Column::Name), "100%_"))
            .build(DbBackend::Postgres)
            .to_string();
        assert!(sql.contains(r#""lists"."name" ILIKE"#), "{sql}");
        assert!(sql.contains(r"100\\%\\_"), "{sql}");
    }

    #[test]
    fn query_normalization() {
        assert_eq!(normalize_query("   "), None);
        assert_eq!(normalize_query("  hi ").as_deref(), Some("hi"));
        assert_eq!(normalize_query(&"x".repeat(500)).unwrap().len(), 100);
    }

    fn hit(kind: HitKind, title: &str) -> Hit {
        Hit {
            kind,
            id: 1,
            title: title.into(),
            subtitle: None,
            brand_id: 1,
            list_id: None,
        }
    }

    #[test]
    fn ranking_prefers_exact_then_prefix() {
        let hits = vec![
            hit(HitKind::Campaign, "Big news"),
            hit(HitKind::Template, "News"),
            hit(HitKind::List, "Newsletter"),
            hit(HitKind::Brand, "The news co"),
        ];
        let ranked = rank_and_cap(hits, "news", 3);
        let titles: Vec<_> = ranked.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(titles, vec!["News", "Newsletter", "The news co"]);
    }
}
