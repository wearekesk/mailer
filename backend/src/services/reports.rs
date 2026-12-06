//! Campaign and autoresponder-email reports: header facts, totals, rates,
//! health score, links, countries, devices/clients, timeline, and the
//! recipient drill-downs.
//!
//! Sources:
//! - **Opens / clicks** come from `tracking_events` (timestamped and
//!   classified), counting human traffic only by default: events flagged
//!   `is_bot` or `is_mpp` (see `services::user_agent`) are reported as
//!   `machine_opens` / `machine_clicks`. Emails sent before event tracking
//!   existed fall back to the legacy CSVs (`campaigns.opens`,
//!   `links.clicks`), which never contain machine traffic.
//! - **Delivered / bounced / complained** are attributed from the
//!   `deliveries` rows (`services::deliveries`). Without any provider events
//!   (SMTP without SES event publishing) they fall back to the subscriber
//!   flags under Sendy's convention (`last_campaign` / `last_ares` points at
//!   the email that caused the change).
//! - **Countries** come from the opens CSV (`sid:country`).
//!
//! Every query is a grouped aggregate; nothing loops over recipients.

use std::collections::{BTreeMap, HashMap, HashSet};

use sea_orm::sea_query::{Alias, Expr, ExprTrait};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, Order, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};

use crate::auth::{Actor, Area};
use crate::database::entities::{
    ares, ares_emails, campaigns, links, lists, seg, subscribers, tracking_events,
};
use crate::services::authz;
use crate::services::deliveries::{self, DeliveryCounts, DeliveryFilter, DeliveryRecipient};
use crate::services::pagination::{self, Page, PageRequest};
use crate::services::user_agent::DeviceKind;
use crate::utils::errors::{AppError, AppResult};

/// What the report is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportSource {
    Campaign(i32),
    AresEmail(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkClicks {
    /// `links.id` (0 for legacy rows without an id).
    pub link_id: i32,
    pub url: String,
    pub clicks: i64,
    pub unique_clicks: i64,
}

/// Campaign / email facts shown in the report header.
#[derive(Debug, Clone, Default)]
pub struct ReportHeader {
    pub title: String,
    pub subject: String,
    pub sent_at: Option<i64>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    /// `(list id, name)` of the audience lists.
    pub lists: Vec<(i32, String)>,
    /// `(segment id, name)` of the audience segments.
    pub segments: Vec<(i32, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct ReportSummary {
    pub header: ReportHeader,
    /// Total targeted.
    pub recipients: i64,
    pub to_send: i64,
    /// Human opens/clicks (bots and Apple MPP excluded).
    pub unique_opens: i64,
    pub total_opens: i64,
    pub unique_clickers: i64,
    pub total_clicks: i64,
    /// Opens/clicks flagged as bot or Apple MPP.
    pub machine_opens: i64,
    pub machine_clicks: i64,
    pub unsubscribed: i64,
    pub bounced_hard: i64,
    pub bounced_soft: i64,
    pub complained: i64,
    /// Attribution from the delivery log.
    pub delivery: DeliveryCounts,
    /// Sorted by clicks, descending.
    pub links: Vec<LinkClicks>,
    /// `(ISO country or "??", opens)`, sorted descending.
    pub countries: Vec<(String, i64)>,
    /// Unique human openers/clickers per device kind, descending.
    pub devices: Vec<(DeviceKind, i64)>,
    /// Unique human openers/clickers per client, descending.
    pub clients: Vec<(String, i64)>,
}

impl ReportSummary {
    /// Rate against the number of recipients (legacy helper).
    pub fn rate(&self, n: i64) -> f64 {
        ratio(n, self.recipients)
    }

    pub fn bounced(&self) -> i64 {
        self.bounced_hard + self.bounced_soft
    }

    /// Whether delivery numbers come from provider events.
    pub fn delivery_tracked(&self) -> bool {
        self.delivery.has_events()
    }

    /// Messages handed to the provider.
    pub fn sent(&self) -> i64 {
        if self.delivery.sent > 0 {
            self.delivery.sent
        } else {
            self.recipients
        }
    }

    /// Delivered: from provider events where available, else sent minus
    /// bounces.
    pub fn delivered(&self) -> i64 {
        if self.delivery_tracked() {
            self.delivery.delivered
        } else {
            std::cmp::max(self.sent() - self.bounced(), 0)
        }
    }

    /// Delivered recipients who never opened (human opens).
    pub fn unopened(&self) -> i64 {
        std::cmp::max(self.delivered() - self.unique_opens, 0)
    }

    pub fn rates(&self) -> Rates {
        Rates::compute(self)
    }

    pub fn score(&self) -> Score {
        Score::compute(&self.rates(), self.sent())
    }
}

/// `n / d` bounded to 0..1 (0 when `d` is 0).
pub fn ratio(n: i64, d: i64) -> f64 {
    if d <= 0 || n <= 0 {
        0.0
    } else {
        (n as f64 / d as f64).min(1.0)
    }
}

/// Report rates, all 0..1. Engagement rates use *delivered* as the
/// denominator (see [`ReportSummary::delivered`]); delivery and bounce rates
/// use *sent*.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rates {
    pub delivery_rate: f64,
    pub bounce_rate: f64,
    pub complaint_rate: f64,
    pub unsubscribe_rate: f64,
    pub open_rate: f64,
    pub click_rate: f64,
    pub click_to_open_rate: f64,
}

impl Rates {
    pub fn compute(s: &ReportSummary) -> Self {
        let (sent, delivered) = (s.sent(), s.delivered());
        Self {
            delivery_rate: ratio(delivered, sent),
            bounce_rate: ratio(s.bounced(), sent),
            complaint_rate: ratio(s.complained, delivered),
            unsubscribe_rate: ratio(s.unsubscribed, delivered),
            open_rate: ratio(s.unique_opens, delivered),
            click_rate: ratio(s.unique_clickers, delivered),
            click_to_open_rate: ratio(s.unique_clickers, s.unique_opens),
        }
    }
}

// ── Health score ────────────────────────────────────────────────────────────

/// Baseline open rate (≈ industry median, human opens).
pub const BASELINE_OPEN_RATE: f64 = 0.20;
/// Baseline click rate.
pub const BASELINE_CLICK_RATE: f64 = 0.025;
/// Bounce rate tolerated before penalties.
pub const BOUNCE_ALLOWANCE: f64 = 0.02;
/// Unsubscribe rate tolerated before penalties.
pub const UNSUBSCRIBE_ALLOWANCE: f64 = 0.005;

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreFactor {
    pub label: &'static str,
    /// Signed points contributed to the score.
    pub impact: f64,
    /// The rate behind the factor (0..1).
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// 0..=100
    pub value: i32,
    pub factors: Vec<ScoreFactor>,
}

impl Score {
    /// Deterministic campaign health score, 0–100:
    ///
    /// | factor          | points                                                   |
    /// |-----------------|----------------------------------------------------------|
    /// | open rate       | `+35 × min(open / 0.20, 1.5) / 1.5` (baseline ≈ +23)      |
    /// | click rate      | `+35 × min(click / 0.025, 1.5) / 1.5` (baseline ≈ +23)    |
    /// | delivery rate   | `+30 × delivery`                                         |
    /// | bounce rate     | `−min(40, 500 × max(bounce − 0.02, 0))` (5 % → −15)      |
    /// | complaint rate  | `−min(40, 10 000 × complaint)` (0.1 % → −10)             |
    /// | unsubscribe     | `−min(20, 1 000 × max(unsub − 0.005, 0))` (1 % → −5)     |
    ///
    /// The sum is rounded and clamped to 0..=100. Nothing sent → 0.
    pub fn compute(r: &Rates, sent: i64) -> Self {
        if sent <= 0 {
            return Self {
                value: 0,
                factors: Vec::new(),
            };
        }
        let scaled = |rate: f64, base: f64| 35.0 * (rate / base).min(1.5) / 1.5;
        let factors = vec![
            ScoreFactor {
                label: "Open rate",
                impact: scaled(r.open_rate, BASELINE_OPEN_RATE),
                value: r.open_rate,
            },
            ScoreFactor {
                label: "Click rate",
                impact: scaled(r.click_rate, BASELINE_CLICK_RATE),
                value: r.click_rate,
            },
            ScoreFactor {
                label: "Delivery rate",
                impact: 30.0 * r.delivery_rate,
                value: r.delivery_rate,
            },
            ScoreFactor {
                label: "Bounce rate",
                impact: -(500.0 * (r.bounce_rate - BOUNCE_ALLOWANCE).max(0.0)).min(40.0),
                value: r.bounce_rate,
            },
            ScoreFactor {
                label: "Complaint rate",
                impact: -(10_000.0 * r.complaint_rate).min(40.0),
                value: r.complaint_rate,
            },
            ScoreFactor {
                label: "Unsubscribe rate",
                impact: -(1_000.0 * (r.unsubscribe_rate - UNSUBSCRIBE_ALLOWANCE).max(0.0))
                    .min(20.0),
                value: r.unsubscribe_rate,
            },
        ];
        let total: f64 = factors.iter().map(|f| f.impact).sum();
        let factors = factors
            .into_iter()
            .map(|f| ScoreFactor {
                // `+ 0.0` normalises -0.0.
                impact: (f.impact * 10.0).round() / 10.0 + 0.0,
                ..f
            })
            .collect();
        Self {
            value: total.round().clamp(0.0, 100.0) as i32,
            factors,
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

/// Legacy link row: `(id, url, clicks CSV)`.
pub type LinkRow = (i32, Option<String>, Option<String>);

/// `(per-link stats sorted desc, unique clickers, total clicks)` from the
/// legacy CSVs (links without clicks included, with zero counts).
pub fn summarize_clicks(rows: &[LinkRow]) -> (Vec<LinkClicks>, i64, i64) {
    let mut all: HashSet<i32> = HashSet::new();
    let mut total = 0i64;
    let mut out = Vec::new();
    for (id, url, csv) in rows {
        let ids: Vec<i32> = csv
            .as_deref()
            .unwrap_or("")
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .collect();
        let unique: HashSet<i32> = ids.iter().copied().collect();
        all.extend(&unique);
        total += ids.len() as i64;
        out.push(LinkClicks {
            link_id: *id,
            url: url.clone().unwrap_or_default(),
            clicks: ids.len() as i64,
            unique_clicks: unique.len() as i64,
        });
    }
    sort_links(&mut out);
    (out, all.len() as i64, total)
}

fn sort_links(links: &mut [LinkClicks]) {
    links.sort_by(|a, b| {
        b.clicks
            .cmp(&a.clicks)
            .then_with(|| a.url.cmp(&b.url))
            .then_with(|| a.link_id.cmp(&b.link_id))
    });
}

/// Event counts of one kind, split human / machine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EventCounts {
    pub human_total: i64,
    pub human_unique: i64,
    pub machine_total: i64,
}

/// Fold `(kind, is_bot, is_mpp, events, distinct subscribers)` groups into
/// `(opens, clicks)`.
pub fn fold_event_groups(groups: &[(i16, bool, bool, i64, i64)]) -> (EventCounts, EventCounts) {
    let (mut opens, mut clicks) = (EventCounts::default(), EventCounts::default());
    for &(kind, bot, mpp, n, uniq) in groups {
        let target = match kind {
            tracking_events::KIND_OPEN => &mut opens,
            tracking_events::KIND_CLICK => &mut clicks,
            _ => continue,
        };
        if bot || mpp {
            target.machine_total += n;
        } else {
            target.human_total += n;
            target.human_unique += uniq;
        }
    }
    (opens, clicks)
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

/// Legacy soft bounces: counter > 0 without a hard bounce.
async fn count_soft_bounced<C: ConnectionTrait>(db: &C, source: ReportSource) -> AppResult<i64> {
    use subscribers::Column as S;
    Ok(subscribers::Entity::find()
        .filter(recipient_scope(source))
        .filter(S::BounceSoft.gt(0))
        .filter(
            Condition::any()
                .add(S::Bounced.is_null())
                .add(S::Bounced.ne(1i16)),
        )
        .count(db)
        .await? as i64)
}

fn link_filter(source: ReportSource) -> Condition {
    match source {
        ReportSource::Campaign(id) => Condition::all().add(links::Column::CampaignId.eq(id)),
        ReportSource::AresEmail(id) => Condition::all().add(links::Column::AresEmailsId.eq(id)),
    }
}

async fn link_rows<C: ConnectionTrait>(db: &C, source: ReportSource) -> AppResult<Vec<LinkRow>> {
    Ok(links::Entity::find()
        .select_only()
        .column(links::Column::Id)
        .column(links::Column::Link)
        .column(links::Column::Clicks)
        .filter(link_filter(source))
        .order_by_asc(links::Column::Id)
        .into_tuple()
        .all(db)
        .await?)
}

fn event_scope(source: ReportSource) -> Condition {
    use tracking_events::Column as T;
    match source {
        ReportSource::Campaign(id) => Condition::all().add(T::CampaignId.eq(id)),
        ReportSource::AresEmail(id) => Condition::all().add(T::AresEmailId.eq(id)),
    }
}

fn human() -> Condition {
    use tracking_events::Column as T;
    Condition::all()
        .add(T::IsBot.eq(false))
        .add(T::IsMpp.eq(false))
}

/// `(kind, is_bot, is_mpp, events, distinct subscribers)` per group.
async fn event_groups<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<Vec<(i16, bool, bool, i64, i64)>> {
    use tracking_events::Column as T;
    Ok(tracking_events::Entity::find()
        .select_only()
        .column(T::Kind)
        .column(T::IsBot)
        .column(T::IsMpp)
        .column_as(Expr::col(T::Id).count(), "n")
        .column_as(Expr::col(T::SubscriberId).count_distinct(), "u")
        .filter(event_scope(source))
        .group_by(T::Kind)
        .group_by(T::IsBot)
        .group_by(T::IsMpp)
        .into_tuple()
        .all(db)
        .await?)
}

/// Human clicks per link: `(link id, clicks, unique clickers)`.
async fn link_click_groups<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<HashMap<i32, (i64, i64)>> {
    use tracking_events::Column as T;
    let rows: Vec<(Option<i32>, i64, i64)> = tracking_events::Entity::find()
        .select_only()
        .column(T::LinkId)
        .column_as(Expr::col(T::Id).count(), "n")
        .column_as(Expr::col(T::SubscriberId).count_distinct(), "u")
        .filter(event_scope(source))
        .filter(T::Kind.eq(tracking_events::KIND_CLICK))
        .filter(human())
        .group_by(T::LinkId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, n, u)| id.map(|id| (id, (n, u))))
        .collect())
}

/// Unique human openers/clickers per value of `col` (device or client).
async fn breakdown<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
    col: tracking_events::Column,
) -> AppResult<Vec<(Option<String>, i64)>> {
    use tracking_events::Column as T;
    let mut rows: Vec<(Option<String>, i64)> = tracking_events::Entity::find()
        .select_only()
        .column(col)
        .column_as(Expr::col(T::SubscriberId).count_distinct(), "u")
        .filter(event_scope(source))
        .filter(human())
        .group_by(col)
        .into_tuple()
        .all(db)
        .await?;
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(rows)
}

/// Merge device rows (NULL and unknown values collapse into `Unknown`).
pub fn device_counts(rows: Vec<(Option<String>, i64)>) -> Vec<(DeviceKind, i64)> {
    let mut m: BTreeMap<DeviceKind, i64> = BTreeMap::new();
    for (d, n) in rows {
        *m.entry(DeviceKind::from_db(d.as_deref())).or_insert(0) += n;
    }
    let mut v: Vec<(DeviceKind, i64)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

async fn names<E, C>(db: &C, ids: &[i32]) -> AppResult<Vec<(i32, String)>>
where
    E: EntityTrait,
    C: ConnectionTrait,
    E::Column: NameColumns,
{
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let (id_col, name_col) = E::Column::id_name();
    let rows: Vec<(i32, Option<String>)> = E::find()
        .select_only()
        .column(id_col)
        .column(name_col)
        .filter(id_col.is_in(ids.iter().copied()))
        .order_by_asc(id_col)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, n)| (id, n.unwrap_or_default()))
        .collect())
}

trait NameColumns: Sized {
    fn id_name() -> (Self, Self);
}

impl NameColumns for lists::Column {
    fn id_name() -> (Self, Self) {
        (lists::Column::Id, lists::Column::Name)
    }
}

impl NameColumns for seg::Column {
    fn id_name() -> (Self, Self) {
        (seg::Column::Id, seg::Column::Name)
    }
}

/// Header facts, recipients, to-send and the opens CSV of a source.
async fn header<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<(ReportHeader, i64, i64, String)> {
    match source {
        ReportSource::Campaign(id) => {
            let c = campaigns::Entity::find_by_id(id)
                .one(db)
                .await?
                .ok_or_else(|| AppError::not_found(format!("campaign {id}")))?;
            let audience = crate::services::campaigns::Audience::of(&c);
            let h = ReportHeader {
                title: c.title.clone().unwrap_or_default(),
                subject: c.subject.clone().unwrap_or_default(),
                sent_at: crate::services::campaigns::sent_at(&c).map(|d| d.timestamp()),
                from_name: c.from_name.clone(),
                from_email: c.from_email.clone(),
                lists: names::<lists::Entity, _>(db, &audience.lists).await?,
                segments: names::<seg::Entity, _>(db, &audience.segments).await?,
            };
            Ok((
                h,
                c.recipients.unwrap_or(0) as i64,
                c.to_send.unwrap_or(0) as i64,
                c.opens.unwrap_or_default(),
            ))
        }
        ReportSource::AresEmail(id) => {
            let e = ares_emails::Entity::find_by_id(id)
                .one(db)
                .await?
                .ok_or_else(|| AppError::not_found(format!("autoresponder email {id}")))?;
            let list_id = match e.ares_id {
                Some(aid) => ares::Entity::find_by_id(aid)
                    .one(db)
                    .await?
                    .and_then(|a| a.list),
                None => None,
            };
            let segs = crate::services::campaigns::parse_ids(e.segs.as_deref());
            let h = ReportHeader {
                title: e.title.clone().unwrap_or_default(),
                subject: e.title.clone().unwrap_or_default(),
                sent_at: None,
                from_name: e.from_name.clone(),
                from_email: e.from_email.clone(),
                lists: names::<lists::Entity, _>(db, &list_id.into_iter().collect::<Vec<_>>())
                    .await?,
                segments: names::<seg::Entity, _>(db, &segs).await?,
            };
            let r = e.recipients.unwrap_or(0) as i64;
            Ok((h, r, r, e.opens.unwrap_or_default()))
        }
    }
}

/// Build the summary (no authorization: callers authorize first).
pub(crate) async fn summarize<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<ReportSummary> {
    let (header, recipients, to_send, opens_csv) = header(db, source).await?;
    let (csv_unique_opens, csv_total_opens, countries) = summarize_opens(&opens_csv);
    let link_rows = link_rows(db, source).await?;

    let groups = event_groups(db, source).await?;
    let (opens, clicks) = fold_event_groups(&groups);
    let (unique_opens, total_opens, unique_clickers, total_clicks, link_stats) =
        if groups.is_empty() {
            // Sent before event tracking: legacy CSVs.
            let (links, uc, tc) = summarize_clicks(&link_rows);
            (csv_unique_opens, csv_total_opens, uc, tc, links)
        } else {
            let per_link = link_click_groups(db, source).await?;
            let mut links: Vec<LinkClicks> = link_rows
                .iter()
                .map(|(id, url, _)| {
                    let (n, u) = per_link.get(id).copied().unwrap_or((0, 0));
                    LinkClicks {
                        link_id: *id,
                        url: url.clone().unwrap_or_default(),
                        clicks: n,
                        unique_clicks: u,
                    }
                })
                .collect();
            sort_links(&mut links);
            (
                opens.human_unique,
                opens.human_total,
                clicks.human_unique,
                clicks.human_total,
                links,
            )
        };

    let delivery = deliveries::counts(db, source).await?;
    let (bounced_hard, bounced_soft, complained) = if delivery.has_events() {
        (
            delivery.bounced_hard,
            delivery.bounced_soft,
            delivery.complained,
        )
    } else {
        (
            count_kind(db, source, RecipientKind::Bounced).await?,
            count_soft_bounced(db, source).await?,
            count_kind(db, source, RecipientKind::Complained).await?,
        )
    };

    let devices = device_counts(breakdown(db, source, tracking_events::Column::Device).await?);
    let clients = breakdown(db, source, tracking_events::Column::Client)
        .await?
        .into_iter()
        .map(|(c, n)| (c.unwrap_or_else(|| "Unknown".into()), n))
        .collect();

    Ok(ReportSummary {
        header,
        recipients,
        to_send,
        unique_opens,
        total_opens,
        unique_clickers,
        total_clicks,
        machine_opens: opens.machine_total,
        machine_clicks: clicks.machine_total,
        unsubscribed: count_kind(db, source, RecipientKind::Unsubscribed).await?,
        bounced_hard,
        bounced_soft,
        complained,
        delivery,
        links: link_stats,
        countries,
        devices,
        clients,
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

/// Human opens/clicks over time.
pub async fn timeline<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
    bucket: Bucket,
) -> AppResult<Vec<TimelinePoint>> {
    use tracking_events::Column as T;

    authorize(db, actor, source).await?;
    let step = bucket.secs();
    let bucket_expr = Expr::col(T::CreatedAt).div(step).mul(step);
    let rows: Vec<(i64, i16, i64)> = tracking_events::Entity::find()
        .select_only()
        .column_as(bucket_expr, "bucket")
        .column(T::Kind)
        .column_as(Expr::col(T::Id).count(), "n")
        .filter(event_scope(source))
        .filter(human())
        // Group by the output alias: the bucket expression carries bound
        // parameters, which Postgres won't match against the SELECT list.
        .group_by(Expr::col(Alias::new("bucket")))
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

/// Unsubscribed / bounced / complained recipients (subscriber flags),
/// paginated.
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

// ── Recipient activity ──────────────────────────────────────────────────────

/// Which tracking events an activity listing covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Opened,
    /// Optionally restricted to one link.
    Clicked(Option<i32>),
}

/// One subscriber's activity on an email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityRow {
    pub subscriber_id: i32,
    pub email: String,
    pub name: Option<String>,
    /// First event time.
    pub first_at: i64,
    /// Latest event time.
    pub last_at: i64,
    pub count: i64,
}

/// Subscribers who opened / clicked, with first-event time and counts,
/// ordered by first event. Human events only unless `include_machine`.
/// A `link_id` outside the source is NOT_FOUND.
pub async fn activity<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
    what: Activity,
    include_machine: bool,
    page: PageRequest,
) -> AppResult<Page<ActivityRow>> {
    use tracking_events::Column as T;

    authorize(db, actor, source).await?;
    let mut cond = event_scope(source);
    match what {
        Activity::Opened => cond = cond.add(T::Kind.eq(tracking_events::KIND_OPEN)),
        Activity::Clicked(link) => {
            cond = cond.add(T::Kind.eq(tracking_events::KIND_CLICK));
            if let Some(link_id) = link {
                let owned = links::Entity::find_by_id(link_id)
                    .filter(link_filter(source))
                    .count(db)
                    .await?;
                if owned == 0 {
                    tracing::debug!(link_id, "link not in report source");
                    return Err(AppError::not_found("link"));
                }
                cond = cond.add(T::LinkId.eq(link_id));
            }
        }
    }
    if !include_machine {
        cond = cond.add(human());
    }

    let total: Option<i64> = tracking_events::Entity::find()
        .select_only()
        .column_as(Expr::col(T::SubscriberId).count_distinct(), "u")
        .filter(cond.clone())
        .into_tuple()
        .one(db)
        .await?;
    let rows: Vec<(i32, i64, i64, i64)> = tracking_events::Entity::find()
        .select_only()
        .column(T::SubscriberId)
        .column_as(Expr::col(T::CreatedAt).min(), "first_at")
        .column_as(Expr::col(T::CreatedAt).max(), "last_at")
        .column_as(Expr::col(T::Id).count(), "n")
        .filter(cond)
        .group_by(T::SubscriberId)
        .order_by(Expr::col(T::CreatedAt).min(), Order::Asc)
        .order_by_asc(T::SubscriberId)
        .offset(page.offset)
        .limit(page.limit)
        .into_tuple()
        .all(db)
        .await?;
    let people = deliveries::subscriber_map(db, rows.iter().map(|r| r.0)).await?;
    Ok(Page {
        items: rows
            .into_iter()
            .map(|(sid, first_at, last_at, count)| {
                let p = people.get(&sid);
                ActivityRow {
                    subscriber_id: sid,
                    email: p.and_then(|p| p.0.clone()).unwrap_or_default(),
                    name: p.and_then(|p| p.1.clone()),
                    first_at,
                    last_at,
                    count,
                }
            })
            .collect(),
        total: std::cmp::max(total.unwrap_or(0), 0) as u64,
        offset: page.offset,
    })
}

/// Delivered / bounced / complained recipients from the delivery log.
pub async fn delivery_recipients<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    source: ReportSource,
    filter: DeliveryFilter,
    page: PageRequest,
) -> AppResult<Page<DeliveryRecipient>> {
    authorize(db, actor, source).await?;
    deliveries::recipients(db, source, filter, page).await
}

/// Per-link stats as a page (for the `links` connection).
pub fn link_page(summary: &ReportSummary, page: PageRequest) -> Page<LinkClicks> {
    Page::from_vec(summary.links.clone(), page)
}

// ── Listings / export ───────────────────────────────────────────────────────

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
    let delivery = deliveries::counts(db, source).await?;
    let (bounced, complained) = if delivery.has_events() {
        (delivery.bounced(), delivery.complained)
    } else {
        (
            count_kind(db, source, RecipientKind::Bounced).await?,
            count_kind(db, source, RecipientKind::Complained).await?,
        )
    };
    Ok(QuickStats {
        unique_opens,
        unique_clicks,
        unsubscribed: count_kind(db, source, RecipientKind::Unsubscribed).await?,
        bounced,
        complained,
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
    let rates = r.rates();
    let mut w = csv::Writer::from_writer(Vec::new());
    let io = |e: csv::Error| AppError::Internal(e.to_string());
    w.write_record(["metric", "value"]).map_err(io)?;
    for (k, v) in [
        ("recipients", r.recipients),
        ("to_send", r.to_send),
        ("sent", r.sent()),
        ("delivered", r.delivered()),
        ("unique_opens", r.unique_opens),
        ("total_opens", r.total_opens),
        ("machine_opens", r.machine_opens),
        ("unopened", r.unopened()),
        ("unique_clickers", r.unique_clickers),
        ("total_clicks", r.total_clicks),
        ("unsubscribed", r.unsubscribed),
        ("bounced", r.bounced()),
        ("bounced_hard", r.bounced_hard),
        ("bounced_soft", r.bounced_soft),
        ("complained", r.complained),
        ("score", r.score().value as i64),
    ] {
        w.write_record([k, &v.to_string()]).map_err(io)?;
    }
    for (k, v) in [
        ("delivery_rate", rates.delivery_rate),
        ("open_rate", rates.open_rate),
        ("click_rate", rates.click_rate),
        ("click_to_open_rate", rates.click_to_open_rate),
        ("bounce_rate", rates.bounce_rate),
        ("complaint_rate", rates.complaint_rate),
        ("unsubscribe_rate", rates.unsubscribe_rate),
    ] {
        w.write_record([k, &format!("{v:.4}")]).map_err(io)?;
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
            (1, Some("https://a".into()), Some("1,2,1".into())),
            (2, Some("https://b".into()), Some("".into())),
            (3, Some("https://c".into()), Some("3".into())),
        ];
        let (links, unique, total) = summarize_clicks(&rows);
        assert_eq!((unique, total), (3, 4));
        assert_eq!(links.len(), 3);
        assert_eq!(
            links[0],
            LinkClicks {
                link_id: 1,
                url: "https://a".into(),
                clicks: 3,
                unique_clicks: 2
            }
        );
    }

    #[test]
    fn event_groups_split_human_and_machine() {
        let (o, c) = fold_event_groups(&[
            (tracking_events::KIND_OPEN, false, false, 10, 6),
            (tracking_events::KIND_OPEN, false, true, 7, 7),
            (tracking_events::KIND_OPEN, true, false, 2, 1),
            (tracking_events::KIND_CLICK, false, false, 4, 3),
            (tracking_events::KIND_CLICK, true, false, 5, 5),
            (9, false, false, 100, 100),
        ]);
        assert_eq!(
            o,
            EventCounts {
                human_total: 10,
                human_unique: 6,
                machine_total: 9
            }
        );
        assert_eq!(
            c,
            EventCounts {
                human_total: 4,
                human_unique: 3,
                machine_total: 5
            }
        );
    }

    #[test]
    fn devices_merge_unknowns() {
        let v = device_counts(vec![
            (Some("mobile".into()), 5),
            (None, 1),
            (Some("weird".into()), 2),
            (Some("desktop".into()), 3),
        ]);
        assert_eq!(
            v,
            vec![
                (DeviceKind::Mobile, 5),
                (DeviceKind::Desktop, 3),
                (DeviceKind::Unknown, 3),
            ]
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
        assert_eq!(ratio(-1, 5), 0.0);
    }

    fn tracked() -> ReportSummary {
        ReportSummary {
            recipients: 1000,
            unique_opens: 300,
            unique_clickers: 45,
            unsubscribed: 5,
            bounced_hard: 15,
            bounced_soft: 5,
            complained: 1,
            delivery: DeliveryCounts {
                sent: 1000,
                delivered: 970,
                bounced_hard: 15,
                bounced_soft: 5,
                complained: 1,
                rejected: 10,
            },
            ..Default::default()
        }
    }

    #[test]
    fn rate_math_uses_delivered_when_tracked() {
        let s = tracked();
        assert!(s.delivery_tracked());
        assert_eq!(s.sent(), 1000);
        assert_eq!(s.delivered(), 970);
        assert_eq!(s.unopened(), 670);
        assert_eq!(s.bounced(), 20);
        let r = s.rates();
        assert!((r.delivery_rate - 0.97).abs() < 1e-9);
        assert!((r.bounce_rate - 0.02).abs() < 1e-9);
        assert!((r.open_rate - 300.0 / 970.0).abs() < 1e-9);
        assert!((r.click_rate - 45.0 / 970.0).abs() < 1e-9);
        assert!((r.click_to_open_rate - 0.15).abs() < 1e-9);
        assert!((r.complaint_rate - 1.0 / 970.0).abs() < 1e-9);
        assert!((r.unsubscribe_rate - 5.0 / 970.0).abs() < 1e-9);
    }

    #[test]
    fn rate_math_falls_back_without_delivery_events() {
        let s = ReportSummary {
            recipients: 200,
            unique_opens: 50,
            unique_clickers: 10,
            bounced_hard: 8,
            bounced_soft: 2,
            delivery: DeliveryCounts {
                sent: 200,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(!s.delivery_tracked());
        assert_eq!(s.delivered(), 190);
        let r = s.rates();
        assert!((r.open_rate - 50.0 / 190.0).abs() < 1e-9);
        assert!((r.bounce_rate - 0.05).abs() < 1e-9);
        // Legacy emails without delivery rows use recipients as "sent".
        let legacy = ReportSummary {
            recipients: 10,
            unique_opens: 20,
            ..Default::default()
        };
        assert_eq!(legacy.sent(), 10);
        assert_eq!(legacy.rates().open_rate, 1.0);
        assert_eq!(legacy.unopened(), 0);
        assert_eq!(ReportSummary::default().rates(), Rates::default());
    }

    #[test]
    fn score_formula() {
        // Nothing sent.
        assert_eq!(Score::compute(&Rates::default(), 0).value, 0);
        // Baseline campaign: 20 % opens, 2.5 % clicks, all delivered.
        let base = Rates {
            delivery_rate: 1.0,
            open_rate: 0.20,
            click_rate: 0.025,
            ..Default::default()
        };
        let s = Score::compute(&base, 100);
        assert_eq!(s.value, 77); // 23.3 + 23.3 + 30
        assert_eq!(s.factors.len(), 6);
        assert_eq!(s.factors[0].label, "Open rate");
        assert!((s.factors[0].impact - 23.3).abs() < 1e-9);
        // Great campaign caps at 100.
        let great = Rates {
            open_rate: 0.6,
            click_rate: 0.2,
            ..base
        };
        assert_eq!(Score::compute(&great, 100).value, 100);
        // Penalties.
        let bad = Rates {
            bounce_rate: 0.07,
            complaint_rate: 0.002,
            unsubscribe_rate: 0.015,
            ..base
        };
        let s = Score::compute(&bad, 100);
        let impact = |l: &str| s.factors.iter().find(|f| f.label == l).unwrap().impact;
        assert!((impact("Bounce rate") + 25.0).abs() < 1e-9);
        assert!((impact("Complaint rate") + 20.0).abs() < 1e-9);
        assert!((impact("Unsubscribe rate") + 10.0).abs() < 1e-9);
        assert_eq!(s.value, 22);
        // Clamped at 0.
        let awful = Rates {
            bounce_rate: 0.5,
            complaint_rate: 0.05,
            unsubscribe_rate: 0.5,
            ..Default::default()
        };
        assert_eq!(Score::compute(&awful, 100).value, 0);
        // Deterministic.
        assert_eq!(Score::compute(&bad, 100), Score::compute(&bad, 100));
    }

    #[test]
    fn summary_score_uses_rates() {
        let s = tracked();
        assert_eq!(s.score(), Score::compute(&s.rates(), 1000));
        assert!(s.score().value > 0);
    }
}
