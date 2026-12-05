//! Housekeeping: bulk list clean-ups (purges, de-duplication) and
//! cross-list conflict detection.
//!
//! Public operations take the calling [`Actor`] ([`Area::Lists`]) and run
//! each clean-up in a transaction.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter,
    QueryOrder, QuerySelect, TransactionTrait,
};

use crate::auth::{Actor, Area};
use crate::database::entities::{campaigns, links, lists, subscribers, subscribers_seg};
use crate::services::authz;
use crate::services::pagination::{Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Delete unsubscribed/bounced/complained subscribers inactive for `days`.
    PurgeInactive,
    /// Delete unconfirmed subscribers older than `days`.
    PurgeUnconfirmed,
    /// Delete subscribers who opened none of the brand's campaigns sent
    /// within `days` (only subscribers who joined before the window).
    PurgeNoOpens,
    /// Same for clicks.
    PurgeNoClicks,
    /// Remove duplicate emails within the list (keeps the oldest row).
    Dedupe,
}

/// Default look-back when `days` is omitted.
pub const DEFAULT_DAYS: i64 = 90;

/// Run a housekeeping action on a list; returns the rows deleted.
pub async fn run(
    db: &DatabaseConnection,
    actor: &Actor,
    list_id: i32,
    action: Action,
    days: Option<i32>,
) -> AppResult<u64> {
    actor.require(Area::Lists)?;
    let list = authz::list(db, actor, list_id).await?;
    let days = match days {
        Some(d) if !(1..=3650).contains(&d) => {
            return Err(AppError::validation(
                "days",
                "Days must be between 1 and 3650",
            ));
        }
        Some(d) => d as i64,
        None => DEFAULT_DAYS,
    };
    let cutoff = chrono::Utc::now().timestamp() - days * 86_400;
    let txn = db.begin().await?;
    let n = match action {
        Action::PurgeInactive => purge_inactive(&txn, list_id, cutoff).await?,
        Action::PurgeUnconfirmed => purge_unconfirmed(&txn, list_id, cutoff).await?,
        Action::PurgeNoOpens => purge_no_engagement(&txn, &list, cutoff, Engagement::Opens).await?,
        Action::PurgeNoClicks => {
            purge_no_engagement(&txn, &list, cutoff, Engagement::Clicks).await?
        }
        Action::Dedupe => dedupe_list(&txn, list_id).await?,
    };
    txn.commit().await?;
    Ok(n)
}

async fn delete_where<C: ConnectionTrait>(db: &C, cond: Condition) -> AppResult<u64> {
    let ids: Vec<i32> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .filter(cond)
        .into_tuple()
        .all(db)
        .await?;
    delete_ids(db, &ids).await
}

async fn delete_ids<C: ConnectionTrait>(db: &C, ids: &[i32]) -> AppResult<u64> {
    let mut n = 0;
    for chunk in ids.chunks(10_000) {
        subscribers_seg::Entity::delete_many()
            .filter(subscribers_seg::Column::SubscriberId.is_in(chunk.iter().copied()))
            .exec(db)
            .await?;
        n += subscribers::Entity::delete_many()
            .filter(subscribers::Column::Id.is_in(chunk.iter().copied()))
            .exec(db)
            .await?
            .rows_affected;
    }
    Ok(n)
}

fn active() -> Condition {
    Condition::all()
        .add(subscribers::Column::Confirmed.eq(1i16))
        .add(subscribers::Column::Unsubscribed.eq(0i16))
        .add(subscribers::Column::Bounced.eq(0i16))
        .add(subscribers::Column::Complaint.eq(0i16))
}

async fn purge_inactive<C: ConnectionTrait>(db: &C, list_id: i32, cutoff: i64) -> AppResult<u64> {
    use subscribers::Column as S;
    delete_where(
        db,
        Condition::all()
            .add(S::List.eq(list_id))
            .add(S::Timestamp.lt(cutoff))
            .add(
                Condition::any()
                    .add(S::Unsubscribed.eq(1i16))
                    .add(S::Bounced.eq(1i16))
                    .add(S::Complaint.eq(1i16)),
            ),
    )
    .await
}

async fn purge_unconfirmed<C: ConnectionTrait>(
    db: &C,
    list_id: i32,
    cutoff: i64,
) -> AppResult<u64> {
    use subscribers::Column as S;
    delete_where(
        db,
        Condition::all()
            .add(S::List.eq(list_id))
            .add(
                Condition::any()
                    .add(S::Confirmed.eq(0i16))
                    .add(S::Confirmed.is_null()),
            )
            .add(S::Timestamp.lt(cutoff)),
    )
    .await
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Engagement {
    Opens,
    Clicks,
}

/// Subscriber ids in a `campaigns.opens` blob (`sid:country,…`).
fn openers(blob: &str, into: &mut HashSet<i32>) {
    for entry in blob.split(',') {
        if let Some(Ok(sid)) = entry.split(':').next().map(|s| s.trim().parse::<i32>()) {
            into.insert(sid);
        }
    }
}

/// Subscriber ids in a `links.clicks` blob (`sid,sid,…`).
fn clickers(blob: &str, into: &mut HashSet<i32>) {
    for s in blob.split(',') {
        if let Ok(sid) = s.trim().parse::<i32>() {
            into.insert(sid);
        }
    }
}

async fn purge_no_engagement<C: ConnectionTrait>(
    db: &C,
    list: &lists::Model,
    cutoff: i64,
    kind: Engagement,
) -> AppResult<u64> {
    let brand_id = list.app.unwrap_or_default();
    // Campaigns of this brand sent within the window (`sent` is a string
    // epoch, filtered in memory).
    let recent: Vec<campaigns::Model> = campaigns::Entity::find()
        .filter(campaigns::Column::App.eq(brand_id))
        .filter(campaigns::Column::Sent.is_not_null())
        .filter(campaigns::Column::Sent.ne(""))
        .all(db)
        .await?
        .into_iter()
        .filter(|c| {
            c.sent
                .as_deref()
                .and_then(|s| s.trim().parse::<i64>().ok())
                .is_some_and(|t| t >= cutoff)
        })
        .collect();
    if recent.is_empty() {
        return Ok(0);
    }
    let mut engaged = HashSet::new();
    match kind {
        Engagement::Opens => {
            for c in &recent {
                openers(c.opens.as_deref().unwrap_or(""), &mut engaged);
            }
        }
        Engagement::Clicks => {
            let blobs: Vec<Option<String>> = links::Entity::find()
                .select_only()
                .column(links::Column::Clicks)
                .filter(links::Column::CampaignId.is_in(recent.iter().map(|c| c.id)))
                .into_tuple()
                .all(db)
                .await?;
            for b in blobs.into_iter().flatten() {
                clickers(&b, &mut engaged);
            }
        }
    }
    // Only subscribers who were on the list for the whole window.
    let candidates: Vec<(i32, Option<i64>)> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .column(subscribers::Column::JoinDate)
        .filter(subscribers::Column::List.eq(list.id))
        .filter(active())
        .into_tuple()
        .all(db)
        .await?;
    let doomed: Vec<i32> = candidates
        .into_iter()
        .filter(|(id, joined)| joined.is_some_and(|j| j < cutoff) && !engaged.contains(id))
        .map(|(id, _)| id)
        .collect();
    delete_ids(db, &doomed).await
}

/// Ids to delete so each (case-insensitive) email keeps its lowest id.
pub fn duplicate_ids(rows: &[(i32, Option<String>)]) -> Vec<i32> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut sorted: Vec<&(i32, Option<String>)> = rows.iter().collect();
    sorted.sort_by_key(|(id, _)| *id);
    for (id, email) in sorted {
        let key = email.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        if key.is_empty() {
            continue;
        }
        if !seen.insert(key) {
            out.push(*id);
        }
    }
    out
}

async fn dedupe_list<C: ConnectionTrait>(db: &C, list_id: i32) -> AppResult<u64> {
    let rows: Vec<(i32, Option<String>)> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Id)
        .column(subscribers::Column::Email)
        .filter(subscribers::Column::List.eq(list_id))
        .order_by_asc(subscribers::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    delete_ids(db, &duplicate_ids(&rows)).await
}

// ── Conflicts ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRow {
    pub email: String,
    pub list_count: i64,
    pub list_names: Vec<String>,
}

/// Group `(email, list_id)` pairs into emails present on several lists,
/// sorted by list count (desc) then email.
pub fn find_conflicts(
    pairs: Vec<(Option<String>, Option<i32>)>,
    names: &HashMap<i32, String>,
) -> Vec<ConflictRow> {
    let mut by_email: BTreeMap<String, BTreeSet<i32>> = BTreeMap::new();
    for (email, list) in pairs {
        let (Some(email), Some(list)) = (email, list) else {
            continue;
        };
        let key = email.trim().to_ascii_lowercase();
        if !key.is_empty() {
            by_email.entry(key).or_default().insert(list);
        }
    }
    let mut out: Vec<ConflictRow> = by_email
        .into_iter()
        .filter(|(_, l)| l.len() > 1)
        .map(|(email, l)| ConflictRow {
            email,
            list_count: l.len() as i64,
            list_names: l
                .iter()
                .map(|id| names.get(id).cloned().unwrap_or_default())
                .collect(),
        })
        .collect();
    out.sort_by(|a, b| b.list_count.cmp(&a.list_count).then(a.email.cmp(&b.email)));
    out
}

/// Emails subscribed to more than one list of a brand.
pub async fn conflicts<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    brand_id: i32,
    page: PageRequest,
) -> AppResult<Page<ConflictRow>> {
    actor.require(Area::Lists)?;
    authz::brand(db, actor, brand_id).await?;
    let names: HashMap<i32, String> = lists::Entity::find()
        .filter(lists::Column::App.eq(brand_id))
        .all(db)
        .await?
        .into_iter()
        .map(|l| (l.id, l.name.unwrap_or_default()))
        .collect();
    if names.is_empty() {
        return Ok(Page::from_vec(Vec::new(), page));
    }
    let pairs: Vec<(Option<String>, Option<i32>)> = subscribers::Entity::find()
        .select_only()
        .column(subscribers::Column::Email)
        .column(subscribers::Column::List)
        .filter(subscribers::Column::List.is_in(names.keys().copied()))
        .into_tuple()
        .all(db)
        .await?;
    Ok(Page::from_vec(find_conflicts(pairs, &names), page))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupe_keeps_lowest_id() {
        let rows = vec![
            (5, Some("A@x.io".into())),
            (2, Some("a@x.io".into())),
            (3, Some("b@x.io".into())),
            (4, None),
            (9, Some(" a@x.io ".into())),
        ];
        assert_eq!(duplicate_ids(&rows), vec![5, 9]);
    }

    #[test]
    fn conflicts_grouped_and_sorted() {
        let names: HashMap<i32, String> =
            [(1, "One".into()), (2, "Two".into()), (3, "Three".into())].into();
        let pairs = vec![
            (Some("x@a.io".into()), Some(1)),
            (Some("X@a.io".into()), Some(2)),
            (Some("y@a.io".into()), Some(1)),
            (Some("z@a.io".into()), Some(1)),
            (Some("z@a.io".into()), Some(2)),
            (Some("z@a.io".into()), Some(3)),
            (Some("y@a.io".into()), Some(1)),
        ];
        let c = find_conflicts(pairs, &names);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].email, "z@a.io");
        assert_eq!(c[0].list_count, 3);
        assert_eq!(c[1].list_names, vec!["One", "Two"]);
    }

    #[test]
    fn engagement_blobs() {
        let mut s = HashSet::new();
        openers("1:US,2:,x", &mut s);
        clickers("3, 4,bad", &mut s);
        assert_eq!(s, HashSet::from([1, 2, 3, 4]));
    }
}
