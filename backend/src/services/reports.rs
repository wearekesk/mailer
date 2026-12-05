//! Campaign and autoresponder-email reports: totals, top links, countries,
//! timeline, and the unsubscribed / bounced / complained recipients.
//!
//! Opens come from the legacy `opens` CSV (`sid:country,…`), clicks from
//! `links.clicks` (CSV of subscriber ids), the timeline from
//! `tracking_events`. Status lists use Sendy's convention: a subscriber's
//! `last_campaign` / `last_ares` points at the email that caused the change.

use std::collections::{BTreeMap, HashMap, HashSet};

use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect,
};

use crate::auth::{Actor, Area};
use crate::database::entities::{ares_emails, campaigns, links, subscribers, tracking_events};
use crate::services::authz;
use crate::services::pagination::{self, Page, PageRequest};
use crate::utils::errors::{AppError, AppResult};

/// What the report is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportSource {
    Campaign(i32),
    AresEmail(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkClicks {
    pub url: String,
    pub clicks: i64,
    pub unique_clicks: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ReportSummary {
    pub recipients: i64,
    pub to_send: i64,
    pub unique_opens: i64,
    pub total_opens: i64,
    pub unique_clickers: i64,
    pub total_clicks: i64,
    pub unsubscribed: i64,
    pub bounced: i64,
    pub complained: i64,
    /// Sorted by clicks, descending.
    pub links: Vec<LinkClicks>,
    /// `(ISO country or "??", opens)`, sorted descending.
    pub countries: Vec<(String, i64)>,
}

impl ReportSummary {
    pub fn rate(&self, n: i64) -> f64 {
        if self.recipients <= 0 {
            0.0
        } else {
            (n as f64 / self.recipients as f64).min(1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipientKind {
    Unsubscribed,
    Bounced,
    Complained,
}

#[derive(Debug, Clone)]
pub struct RecipientRow {
    pub subscriber_id: i32,
    pub email: String,
    pub name: Option<String>,
    pub at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Hour,
    Day,
}

impl Bucket {
    fn secs(self) -> i64 {
        match self {
            Bucket::Hour => 3_600,
            Bucket::Day => 86_400,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelinePoint {
    pub at: i64,
    pub opens: i64,
    pub clicks: i64,
}

// ── Authorization ───────────────────────────────────────────────────────────

/// Authorize access to a report source.
pub async fn authorize<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
) -> AppResult<()> {
    match source {
        ReportSource::Campaign(id) => {
            actor.require(Area::Campaigns)?;
            authz::campaign(db, actor, id).await?;
        }
        ReportSource::AresEmail(id) => {
            actor.require(Area::Lists)?;
            authz::autoresponder_email(db, actor, id).await?;
        }
    }
    Ok(())
}

// ── Pure helpers ────────────────────────────────────────────────────────────

/// `(unique opens, total opens, countries)` from an opens CSV.
pub fn summarize_opens(raw: &str) -> (i64, i64, Vec<(String, i64)>) {
    let mut unique: HashSet<i32> = HashSet::new();
    let mut total = 0i64;
    let mut by_country: HashMap<String, i64> = HashMap::new();
    for entry in raw.split(',').filter(|e| !e.is_empty()) {
        let mut parts = entry.splitn(2, ':');
        let Some(sid) = parts.next().and_then(|s| s.trim().parse::<i32>().ok()) else {
            continue;
        };
        let country = parts
            .next()
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| c.len() == 2)
            .unwrap_or_else(|| "??".to_string());
        unique.insert(sid);
        total += 1;
        *by_country.entry(country).or_insert(0) += 1;
    }
    let mut countries: Vec<(String, i64)> = by_country.into_iter().collect();
    countries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    (unique.len() as i64, total, countries)
}

/// `(per-link stats sorted desc, unique clickers, total clicks)`.
pub fn summarize_clicks(rows: &[(Option<String>, Option<String>)]) -> (Vec<LinkClicks>, i64, i64) {
    let mut all: HashSet<i32> = HashSet::new();
    let mut total = 0i64;
    let mut out = Vec::new();
    for (url, csv) in rows {
        let ids: Vec<i32> = csv
            .as_deref()
            .unwrap_or("")
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .collect();
        if ids.is_empty() {
            continue;
        }
        let unique: HashSet<i32> = ids.iter().copied().collect();
        all.extend(&unique);
        total += ids.len() as i64;
        out.push(LinkClicks {
            url: url.clone().unwrap_or_default(),
            clicks: ids.len() as i64,
            unique_clicks: unique.len() as i64,
        });
    }
    out.sort_by(|a, b| b.clicks.cmp(&a.clicks).then_with(|| a.url.cmp(&b.url)));
    (out, all.len() as i64, total)
}

/// Fill empty buckets between the first and last event with zeros
/// (bounded to `max_points`, keeping the most recent).
pub fn fill_timeline(
    counts: &BTreeMap<i64, (i64, i64)>,
    bucket: Bucket,
    max_points: usize,
) -> Vec<TimelinePoint> {
    let (Some(first), Some(last)) = (counts.keys().next(), counts.keys().next_back()) else {
        return Vec::new();
    };
    let step = bucket.secs();
    let span = ((last - first) / step + 1) as usize;
    let start = if span > max_points {
        last - (max_points as i64 - 1) * step
    } else {
        *first
    };
    let mut out = Vec::new();
    let mut t = start;
    while t <= *last {
        let (opens, clicks) = counts.get(&t).copied().unwrap_or((0, 0));
        out.push(TimelinePoint {
            at: t,
            opens,
            clicks,
        });
        t += step;
    }
    out
}

// ── Queries ─────────────────────────────────────────────────────────────────

fn recipient_scope(source: ReportSource) -> Condition {
    match source {
        ReportSource::Campaign(id) => {
            Condition::all().add(subscribers::Column::LastCampaign.eq(id))
        }
        ReportSource::AresEmail(id) => Condition::all().add(subscribers::Column::LastAres.eq(id)),
    }
}

fn kind_filter(kind: RecipientKind) -> Condition {
    let col = match kind {
        RecipientKind::Unsubscribed => subscribers::Column::Unsubscribed,
        RecipientKind::Bounced => subscribers::Column::Bounced,
        RecipientKind::Complained => subscribers::Column::Complaint,
    };
    Condition::all().add(col.eq(1i16))
}

async fn count_kind<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
    kind: RecipientKind,
) -> AppResult<i64> {
    Ok(subscribers::Entity::find()
        .filter(recipient_scope(source))
        .filter(kind_filter(kind))
        .count(db)
        .await? as i64)
}

async fn link_rows<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<Vec<(Option<String>, Option<String>)>> {
    let filter = match source {
        ReportSource::Campaign(id) => links::Column::CampaignId.eq(id),
        ReportSource::AresEmail(id) => links::Column::AresEmailsId.eq(id),
    };
    Ok(links::Entity::find()
        .select_only()
        .column(links::Column::Link)
        .column(links::Column::Clicks)
        .filter(filter)
        .order_by_asc(links::Column::Id)
        .into_tuple()
        .all(db)
        .await?)
}

/// Build the summary (no authorization: callers authorize first).
pub(crate) async fn summarize<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<ReportSummary> {
    let (recipients, to_send, opens) = match source {
        ReportSource::Campaign(id) => {
            let c = campaigns::Entity::find_by_id(id)
                .one(db)
                .await?
                .ok_or_else(|| AppError::not_found(format!("campaign {id}")))?;
            (
                c.recipients.unwrap_or(0) as i64,
                c.to_send.unwrap_or(0) as i64,
                c.opens.unwrap_or_default(),
            )
        }
        ReportSource::AresEmail(id) => {
            let e = ares_emails::Entity::find_by_id(id)
                .one(db)
                .await?
                .ok_or_else(|| AppError::not_found(format!("autoresponder email {id}")))?;
            let r = e.recipients.unwrap_or(0) as i64;
            (r, r, e.opens.unwrap_or_default())
        }
    };
    let (unique_opens, total_opens, countries) = summarize_opens(&opens);
    let (links, unique_clickers, total_clicks) = summarize_clicks(&link_rows(db, source).await?);
    Ok(ReportSummary {
        recipients,
        to_send,
        unique_opens,
        total_opens,
        unique_clickers,
        total_clicks,
        unsubscribed: count_kind(db, source, RecipientKind::Unsubscribed).await?,
        bounced: count_kind(db, source, RecipientKind::Bounced).await?,
        complained: count_kind(db, source, RecipientKind::Complained).await?,
        links,
        countries,
    })
}

/// Authorized report summary.
pub async fn report<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
) -> AppResult<ReportSummary> {
    authorize(db, actor, source).await?;
    summarize(db, source).await
}

/// Opens/clicks over time.
pub async fn timeline<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
    bucket: Bucket,
) -> AppResult<Vec<TimelinePoint>> {
    use sea_orm::sea_query::{Expr, ExprTrait};
    use tracking_events::Column as T;

    authorize(db, actor, source).await?;
    let step = bucket.secs();
    let bucket_expr = Expr::col(T::CreatedAt).div(step).mul(step);
    let filter = match source {
        ReportSource::Campaign(id) => T::CampaignId.eq(id),
        ReportSource::AresEmail(id) => T::AresEmailId.eq(id),
    };
    let rows: Vec<(i64, i16, i64)> = tracking_events::Entity::find()
        .select_only()
        .column_as(bucket_expr, "bucket")
        .column(T::Kind)
        .column_as(Expr::col(T::Id).count(), "n")
        .filter(filter)
        // Group by the output alias: the bucket expression carries bound
        // parameters, which Postgres won't match against the SELECT list.
        .group_by(Expr::col(sea_orm::sea_query::Alias::new("bucket")))
        .group_by(T::Kind)
        .into_tuple()
        .all(db)
        .await?;
    let mut counts: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for (at, kind, n) in rows {
        let e = counts.entry(at).or_insert((0, 0));
        if kind == tracking_events::KIND_OPEN {
            e.0 += n;
        } else if kind == tracking_events::KIND_CLICK {
            e.1 += n;
        }
    }
    let max = match bucket {
        Bucket::Hour => 24 * 31,
        Bucket::Day => 366,
    };
    Ok(fill_timeline(&counts, bucket, max))
}

/// Unsubscribed / bounced / complained recipients, paginated.
pub async fn recipients<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
    kind: RecipientKind,
    page: PageRequest,
) -> AppResult<Page<RecipientRow>> {
    authorize(db, actor, source).await?;
    let select = subscribers::Entity::find()
        .filter(recipient_scope(source))
        .filter(kind_filter(kind))
        .order_by_asc(subscribers::Column::Id);
    Ok(pagination::fetch(db, select, page)
        .await?
        .map(|s| RecipientRow {
            subscriber_id: s.id,
            email: s.email.unwrap_or_default(),
            name: s.name,
            at: s.timestamp,
        }))
}

/// Cheap per-campaign stats for listings.
#[derive(Debug, Clone, Default)]
pub struct QuickStats {
    pub unique_opens: i64,
    pub unique_clicks: i64,
    pub unsubscribed: i64,
    pub bounced: i64,
    pub complained: i64,
}

pub(crate) async fn quick_stats<C: ConnectionTrait>(
    db: &C,
    c: &campaigns::Model,
) -> AppResult<QuickStats> {
    let source = ReportSource::Campaign(c.id);
    let (unique_opens, _, _) = summarize_opens(c.opens.as_deref().unwrap_or(""));
    let (_, unique_clicks, _) = summarize_clicks(&link_rows(db, source).await?);
    Ok(QuickStats {
        unique_opens,
        unique_clicks,
        unsubscribed: count_kind(db, source, RecipientKind::Unsubscribed).await?,
        bounced: count_kind(db, source, RecipientKind::Bounced).await?,
        complained: count_kind(db, source, RecipientKind::Complained).await?,
    })
}

/// Authorized campaign stats (GraphQL `Campaign.stats`).
pub async fn stats<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    campaign_id: i32,
) -> AppResult<(campaigns::Model, QuickStats)> {
    actor.require(Area::Campaigns)?;
    let c = authz::campaign(db, actor, campaign_id).await?;
    let s = quick_stats(db, &c).await?;
    Ok((c, s))
}

/// CSV export of a report.
pub async fn csv<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
) -> AppResult<Vec<u8>> {
    let r = report(db, actor, source).await?;
    let mut w = csv::Writer::from_writer(Vec::new());
    let io = |e: csv::Error| AppError::Internal(e.to_string());
    w.write_record(["metric", "value"]).map_err(io)?;
    for (k, v) in [
        ("recipients", r.recipients),
        ("to_send", r.to_send),
        ("unique_opens", r.unique_opens),
        ("total_opens", r.total_opens),
        ("unique_clickers", r.unique_clickers),
        ("total_clicks", r.total_clicks),
        ("unsubscribed", r.unsubscribed),
        ("bounced", r.bounced),
        ("complained", r.complained),
    ] {
        w.write_record([k, &v.to_string()]).map_err(io)?;
    }
    w.write_record(["", ""]).map_err(io)?;
    w.write_record(["link", "clicks"]).map_err(io)?;
    for l in &r.links {
        w.write_record([l.url.as_str(), &l.clicks.to_string()])
            .map_err(io)?;
    }
    w.write_record(["", ""]).map_err(io)?;
    w.write_record(["country", "opens"]).map_err(io)?;
    for (c, n) in &r.countries {
        w.write_record([c.as_str(), &n.to_string()]).map_err(io)?;
    }
    w.into_inner()
        .map_err(|e| AppError::Internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_summary() {
        let (u, t, c) = summarize_opens("1:us,2:GB,1:US,3:,x:US,4:XYZ");
        assert_eq!((u, t), (4, 5));
        assert!(c.contains(&("US".to_string(), 2)));
        assert_eq!(c.last(), Some(&("GB".to_string(), 1)));
        assert!(c.contains(&("??".to_string(), 2)));
        assert_eq!(summarize_opens(""), (0, 0, vec![]));
    }

    #[test]
    fn clicks_summary() {
        let rows = vec![
            (Some("https://a".into()), Some("1,2,1".into())),
            (Some("https://b".into()), Some("".into())),
            (Some("https://c".into()), Some("3".into())),
        ];
        let (links, unique, total) = summarize_clicks(&rows);
        assert_eq!((unique, total), (3, 4));
        assert_eq!(links.len(), 2);
        assert_eq!(
            links[0],
            LinkClicks {
                url: "https://a".into(),
                clicks: 3,
                unique_clicks: 2
            }
        );
    }

    #[test]
    fn timeline_fill() {
        let mut m = BTreeMap::new();
        m.insert(3_600, (2, 1));
        m.insert(3 * 3_600, (1, 0));
        let pts = fill_timeline(&m, Bucket::Hour, 100);
        assert_eq!(pts.len(), 3);
        assert_eq!(
            pts[1],
            TimelinePoint {
                at: 7_200,
                opens: 0,
                clicks: 0
            }
        );
        let pts = fill_timeline(&m, Bucket::Hour, 2);
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0].at, 7_200);
        assert!(fill_timeline(&BTreeMap::new(), Bucket::Day, 10).is_empty());
    }

    #[test]
    fn rates_are_bounded() {
        let s = ReportSummary {
            recipients: 4,
            ..Default::default()
        };
        assert_eq!(s.rate(1), 0.25);
        assert_eq!(s.rate(10), 1.0);
        assert_eq!(ReportSummary::default().rate(3), 0.0);
    }
}
