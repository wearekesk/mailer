//! Campaign and autoresponder-email reports: header facts, totals, rates,
//! health score, links, countries, devices/clients, timeline, and the
//! recipient drill-downs.
//!
//! Sources:
//! - **Opens / clicks** come from `tracking_events` (timestamped and
//!   classified), counting human traffic only: events flagged `is_bot` or
//!   `is_mpp` (see `services::user_agent`) are reported as
//!   `machine_opens` / `machine_clicks`.
//! - **Countries / regions / cities / devices / clients** count unique
//!   subscribers with a human open or click, by the event's attributes.
//! - **Delivered / bounced / complained** are attributed from the
//!   `deliveries` rows (`services::deliveries`). Without any provider events
//!   (SMTP without SES event publishing) they fall back to the subscriber
//!   flags under Sendy's convention (`last_campaign` / `last_ares` points at
//!   the email that caused the change).
//!
//! Every query is a grouped aggregate; nothing loops over recipients.

use std::collections::{BTreeMap, HashMap};

use sea_orm::sea_query::{Alias, Expr, ExprTrait};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, Order, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};

use crate::auth::{Actor, Scope};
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
    /// Sent as plain text only: there is no pixel, so opens aren't tracked
    /// (clicks still count as implicit opens, but rates would mislead).
    pub opens_untracked: bool,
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
    /// `(ISO country, unique human openers/clickers)`, descending; events
    /// without a location are not counted.
    pub countries: Vec<(String, i64)>,
    /// `(region name, unique human openers/clickers)`, descending; known
    /// regions only.
    pub regions: Vec<(String, i64)>,
    /// `(city name, unique human openers/clickers)`, descending; known
    /// cities only.
    pub cities: Vec<(String, i64)>,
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
        if self.header.opens_untracked {
            Score::compute_without_opens(&self.rates(), self.sent())
        } else {
            Score::compute(&self.rates(), self.sent())
        }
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
        Self::build(r, sent, true)
    }

    /// [`Score::compute`] for emails whose opens aren't tracked (plain
    /// text): the open factor is left out and the click factor carries its
    /// weight (`+70 × min(click / 0.025, 1.5) / 1.5`).
    pub fn compute_without_opens(r: &Rates, sent: i64) -> Self {
        Self::build(r, sent, false)
    }

    fn build(r: &Rates, sent: i64, opens: bool) -> Self {
        if sent <= 0 {
            return Self {
                value: 0,
                factors: Vec::new(),
            };
        }
        let scaled = |rate: f64, base: f64| 35.0 * (rate / base).min(1.5) / 1.5;
        let mut factors = Vec::with_capacity(6);
        if opens {
            factors.push(ScoreFactor {
                label: "Open rate",
                impact: scaled(r.open_rate, BASELINE_OPEN_RATE),
                value: r.open_rate,
            });
        }
        let click_weight = if opens { 1.0 } else { 2.0 };
        factors.extend([
            ScoreFactor {
                label: "Click rate",
                impact: click_weight * scaled(r.click_rate, BASELINE_CLICK_RATE),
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
        ]);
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
            actor.require(Scope::ReportsRead)?;
            authz::campaign(db, actor, id).await?;
        }
        ReportSource::AresEmail(id) => {
            actor.require(Scope::ReportsRead)?;
            authz::autoresponder_email(db, actor, id).await?;
        }
    }
    Ok(())
}

// ── Pure helpers ────────────────────────────────────────────────────────────

/// Link row: `(id, url)`.
pub type LinkRow = (i32, Option<String>);

/// Every link of the email with its human `(clicks, unique clickers)`,
/// most clicked first (links without clicks included).
pub fn build_links(rows: &[LinkRow], per_link: &HashMap<i32, (i64, i64)>) -> Vec<LinkClicks> {
    let mut links: Vec<LinkClicks> = rows
        .iter()
        .map(|(id, url)| {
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
    links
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

/// Unique human openers/clickers per value of `col` (device, client,
/// country, region, city).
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

/// Known values of a geo breakdown (`None` collapses into `??` for
/// countries and is dropped for regions/cities).
fn named(rows: Vec<(Option<String>, i64)>, unknown: Option<&str>) -> Vec<(String, i64)> {
    let mut m: BTreeMap<String, i64> = BTreeMap::new();
    for (v, n) in rows {
        let key = match v.filter(|s| !s.is_empty()) {
            Some(s) => s,
            None => match unknown {
                Some(u) => u.to_string(),
                None => continue,
            },
        };
        *m.entry(key).or_insert(0) += n;
    }
    let mut v: Vec<(String, i64)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// Header facts, recipients and to-send of a source.
async fn header<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<(ReportHeader, i64, i64)> {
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
                opens_untracked: !c.body_format.tracks_opens(),
            };
            Ok((
                h,
                c.recipients.unwrap_or(0) as i64,
                c.to_send.unwrap_or(0) as i64,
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
                opens_untracked: !e.body_format.tracks_opens(),
            };
            let r = e.recipients.unwrap_or(0) as i64;
            Ok((h, r, r))
        }
    }
}

/// Build the summary (no authorization: callers authorize first).
pub(crate) async fn summarize<C: ConnectionTrait>(
    db: &C,
    source: ReportSource,
) -> AppResult<ReportSummary> {
    let (header, recipients, to_send) = header(db, source).await?;
    let groups = event_groups(db, source).await?;
    let (opens, clicks) = fold_event_groups(&groups);
    let links = build_links(
        &link_rows(db, source).await?,
        &link_click_groups(db, source).await?,
    );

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

    use tracking_events::Column as T;
    let devices = device_counts(breakdown(db, source, T::Device).await?);
    let countries = named(breakdown(db, source, T::Country).await?, None);
    let regions = named(breakdown(db, source, T::Region).await?, None);
    let cities = named(breakdown(db, source, T::City).await?, None);
    let clients = breakdown(db, source, T::Client)
        .await?
        .into_iter()
        .map(|(c, n)| (c.unwrap_or_else(|| "Unknown".into()), n))
        .collect();

    Ok(ReportSummary {
        header,
        recipients,
        to_send,
        unique_opens: opens.human_unique,
        total_opens: opens.human_total,
        unique_clickers: clicks.human_unique,
        total_clicks: clicks.human_total,
        machine_opens: opens.machine_total,
        machine_clicks: clicks.machine_total,
        unsubscribed: count_kind(db, source, RecipientKind::Unsubscribed).await?,
        bounced_hard,
        bounced_soft,
        complained,
        delivery,
        links,
        countries,
        regions,
        cities,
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
    let (opens, clicks) = fold_event_groups(&event_groups(db, source).await?);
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
        unique_opens: opens.human_unique,
        unique_clicks: clicks.human_unique,
        unsubscribed: count_kind(db, source, RecipientKind::Unsubscribed).await?,
        bounced,
        complained,
    })
}

/// Unique human `(openers, clickers)` per campaign, one grouped query.
pub(crate) async fn unique_engagers<C: ConnectionTrait>(
    db: &C,
    campaign_ids: &[i32],
) -> AppResult<HashMap<i32, (i64, i64)>> {
    use tracking_events::Column as T;
    if campaign_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<(Option<i32>, i16, i64)> = tracking_events::Entity::find()
        .select_only()
        .column(T::CampaignId)
        .column(T::Kind)
        .column_as(Expr::col(T::SubscriberId).count_distinct(), "u")
        .filter(T::CampaignId.is_in(campaign_ids.iter().copied()))
        .filter(human())
        .group_by(T::CampaignId)
        .group_by(T::Kind)
        .into_tuple()
        .all(db)
        .await?;
    let mut out: HashMap<i32, (i64, i64)> = HashMap::new();
    for (cid, kind, n) in rows {
        let Some(cid) = cid else { continue };
        let e = out.entry(cid).or_insert((0, 0));
        if kind == tracking_events::KIND_OPEN {
            e.0 += n;
        } else if kind == tracking_events::KIND_CLICK {
            e.1 += n;
        }
    }
    Ok(out)
}

/// Authorized campaign stats (GraphQL `Campaign.stats`).
pub async fn stats<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    campaign_id: i32,
) -> AppResult<(campaigns::Model, QuickStats)> {
    actor.require(Scope::ReportsRead)?;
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
    // Text-only emails have no pixel: leave open metrics out.
    let opens = !r.header.opens_untracked;
    let open_metric = |k: &str| {
        opens
            || !matches!(
                k,
                "unique_opens"
                    | "total_opens"
                    | "machine_opens"
                    | "unopened"
                    | "open_rate"
                    | "click_to_open_rate"
            )
    };
    let mut w = crate::utils::csv::SafeWriter::new();
    w.record(["metric", "value"])?;
    if !opens {
        w.record(["opens_tracked", "false"])?;
    }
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
    ]
    .into_iter()
    .filter(|(k, _)| open_metric(k))
    {
        w.record([k, &v.to_string()])?;
    }
    for (k, v) in [
        ("delivery_rate", rates.delivery_rate),
        ("open_rate", rates.open_rate),
        ("click_rate", rates.click_rate),
        ("click_to_open_rate", rates.click_to_open_rate),
        ("bounce_rate", rates.bounce_rate),
        ("complaint_rate", rates.complaint_rate),
        ("unsubscribe_rate", rates.unsubscribe_rate),
    ]
    .into_iter()
    .filter(|(k, _)| open_metric(k))
    {
        w.record([k, &format!("{v:.4}")])?;
    }
    w.record(["", ""])?;
    w.record(["link", "clicks"])?;
    for l in &r.links {
        w.record([l.url.as_str(), &l.clicks.to_string()])?;
    }
    w.record(["", ""])?;
    // Without a pixel the counts are clicks only.
    w.record(["country", if opens { "opens" } else { "engaged" }])?;
    for (c, n) in &r.countries {
        w.record([c.as_str(), &n.to_string()])?;
    }
    w.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn links_include_unclicked() {
        let rows = vec![
            (1, Some("https://a".into())),
            (2, Some("https://b".into())),
            (3, Some("https://c".into())),
        ];
        let per = HashMap::from([(1, (3, 2)), (3, (1, 1))]);
        let links = build_links(&rows, &per);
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
        assert_eq!(links[2].clicks, 0);
    }

    #[test]
    fn geo_breakdowns() {
        let rows = vec![
            (Some("US".into()), 4),
            (None, 2),
            (Some("".into()), 1),
            (Some("GB".into()), 4),
        ];
        assert_eq!(
            named(rows.clone(), Some("??")),
            vec![("GB".into(), 4), ("US".into(), 4), ("??".into(), 3)]
        );
        assert_eq!(named(rows, None), vec![("GB".into(), 4), ("US".into(), 4)]);
    }

    /// The pre-migration report parsed the strings directly; the backfill
    /// turns each entry into one human event. Unique/total numbers and
    /// countries derived from the events must match the old parse.
    #[test]
    fn backfilled_numbers_match_legacy_parse() {
        use crate::services::legacy_csv::{parse_clicks, parse_opens};
        let opens = "1:us,2:GB,1:US,3:,x:US,4:XYZ";
        let clicks = [(10, "1,2,1"), (11, ""), (12, "3")];

        // Old algorithm (as it was in this module).
        let old_unique: HashSet<i32> = [1, 2, 3, 4].into();
        let (old_unique_opens, old_total_opens) = (old_unique.len() as i64, 5i64);
        let (old_unique_clickers, old_total_clicks) = (3i64, 4i64);

        // Events as backfilled: (kind, subscriber, link, country).
        let mut events: Vec<(i16, i32, Option<i32>, Option<String>)> = parse_opens(opens)
            .into_iter()
            .map(|(sid, c)| (tracking_events::KIND_OPEN, sid, None, c))
            .collect();
        for (link, raw) in clicks {
            events.extend(
                parse_clicks(raw)
                    .into_iter()
                    .map(|sid| (tracking_events::KIND_CLICK, sid, Some(link), None)),
            );
        }
        let group = |kind: i16| {
            let of: Vec<_> = events.iter().filter(|e| e.0 == kind).collect();
            let uniq: HashSet<i32> = of.iter().map(|e| e.1).collect();
            (kind, false, false, of.len() as i64, uniq.len() as i64)
        };
        let (o, c) = fold_event_groups(&[
            group(tracking_events::KIND_OPEN),
            group(tracking_events::KIND_CLICK),
        ]);
        assert_eq!(
            (o.human_unique, o.human_total),
            (old_unique_opens, old_total_opens)
        );
        assert_eq!(
            (c.human_unique, c.human_total),
            (old_unique_clickers, old_total_clicks)
        );
        // Per link, as `link_click_groups` aggregates.
        let mut per: HashMap<i32, (i64, i64)> = HashMap::new();
        for link in [10, 12] {
            let of: Vec<_> = events.iter().filter(|e| e.2 == Some(link)).collect();
            let uniq: HashSet<i32> = of.iter().map(|e| e.1).collect();
            per.insert(link, (of.len() as i64, uniq.len() as i64));
        }
        let links = build_links(&[(10, None), (11, None), (12, None)], &per);
        assert_eq!(
            (links[0].link_id, links[0].clicks, links[0].unique_clicks),
            (10, 3, 2)
        );
        // Countries: the US subscriber (1) and GB (2) keep their country.
        let us: HashSet<i32> = events
            .iter()
            .filter(|e| e.3.as_deref() == Some("US"))
            .map(|e| e.1)
            .collect();
        assert_eq!(us, [1].into());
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
    fn score_without_opens_weights_clicks() {
        let base = Rates {
            delivery_rate: 1.0,
            open_rate: 0.0,
            click_rate: 0.025,
            ..Default::default()
        };
        let s = Score::compute_without_opens(&base, 100);
        assert_eq!(s.factors.len(), 5);
        assert!(s.factors.iter().all(|f| f.label != "Open rate"));
        assert_eq!(s.value, 77); // 46.7 + 30, same as a baseline tracked campaign
        let mut plain = tracked();
        plain.header.opens_untracked = true;
        assert_eq!(
            plain.score(),
            Score::compute_without_opens(&plain.rates(), plain.sent())
        );
    }

    #[test]
    fn summary_score_uses_rates() {
        let s = tracked();
        assert_eq!(s.score(), Score::compute(&s.rates(), 1000));
        assert!(s.score().value > 0);
    }
}
