//! Campaign / autoresponder-email reports (`CampaignReport`).

use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use chrono::{DateTime, TimeZone, Utc};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db};
use crate::services::deliveries;
use crate::services::reports::{self as svc, RecipientKind, ReportSource, ReportSummary};
use crate::services::user_agent::DeviceKind as DeviceSvc;
use crate::utils::opaque_id::{
    Link as LinkTag, List as ListTag, OpaqueId, Segment as SegmentTag, Subscriber as SubscriberTag,
};

#[derive(SimpleObject)]
pub struct LinkClicks {
    pub url: String,
    pub clicks: i32,
    pub unique_clicks: i32,
}

#[derive(SimpleObject)]
pub struct CountryCount {
    /// ISO 3166-1 alpha-2, or `??` when unknown.
    pub country: String,
    /// Unique subscribers (human opens/clicks for reports).
    pub count: i32,
}

/// A region or city with its unique human openers/clickers.
#[derive(SimpleObject)]
pub struct LocationCount {
    pub name: String,
    pub count: i32,
}

fn locations(rows: &[(String, i64)], first: Option<i32>, default: i32) -> Vec<LocationCount> {
    rows.iter()
        .take(first.unwrap_or(default).clamp(0, 500) as usize)
        .map(|(name, n)| LocationCount {
            name: name.clone(),
            count: clamp(*n),
        })
        .collect()
}

#[derive(SimpleObject)]
pub struct TimelinePoint {
    pub at: DateTime<Utc>,
    pub opens: i32,
    pub clicks: i32,
}

#[derive(SimpleObject)]
pub struct RecipientActivity {
    pub subscriber_id: Option<OpaqueId<SubscriberTag>>,
    pub email: String,
    pub name: Option<String>,
    pub at: Option<DateTime<Utc>>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum TimelineBucket {
    Hour,
    Day,
}

fn ts(secs: i64) -> Option<DateTime<Utc>> {
    Utc.timestamp_opt(secs, 0).single()
}

fn clamp(n: i64) -> i32 {
    n.clamp(0, i32::MAX as i64) as i32
}

/// Report of a campaign or an autoresponder email. Built by an authorized
/// service call; sub-fields re-authorize through the services.
pub struct CampaignReport {
    pub source: ReportSource,
    pub summary: ReportSummary,
}

impl CampaignReport {
    pub async fn load(ctx: &Context<'_>, source: ReportSource) -> Result<Self> {
        let summary = svc::report(db(ctx), actor(ctx)?, source).await?;
        Ok(Self { source, summary })
    }

    async fn recipient_conn(
        &self,
        ctx: &Context<'_>,
        kind: RecipientKind,
        args: Args,
    ) -> Result<Conn<RecipientActivity>> {
        let (db, actor) = (db(ctx), actor(ctx)?);
        let source = self.source;
        paginate(args, |page| async move {
            Ok(svc::recipients(db, actor, source, kind, page)
                .await?
                .map(|r| RecipientActivity {
                    subscriber_id: Some(OpaqueId::new(r.subscriber_id)),
                    email: r.email,
                    name: r.name,
                    at: r.at.and_then(ts),
                }))
        })
        .await
    }
}

#[Object]
impl CampaignReport {
    async fn recipients(&self) -> i32 {
        clamp(self.summary.recipients)
    }

    async fn to_send(&self) -> i32 {
        clamp(self.summary.to_send)
    }

    async fn unique_opens(&self) -> i32 {
        clamp(self.summary.unique_opens)
    }

    async fn total_opens(&self) -> i32 {
        clamp(self.summary.total_opens)
    }

    async fn unique_clickers(&self) -> i32 {
        clamp(self.summary.unique_clickers)
    }

    async fn total_clicks(&self) -> i32 {
        clamp(self.summary.total_clicks)
    }

    async fn unsubscribed(&self) -> i32 {
        clamp(self.summary.unsubscribed)
    }

    async fn bounced(&self) -> i32 {
        clamp(self.summary.bounced())
    }

    async fn complained(&self) -> i32 {
        clamp(self.summary.complained)
    }

    async fn top_links(&self, #[graphql(default = 20)] first: Option<i32>) -> Vec<LinkClicks> {
        self.summary
            .links
            .iter()
            .filter(|l| l.clicks > 0)
            .take(first.unwrap_or(20).clamp(0, 500) as usize)
            .map(|l| LinkClicks {
                url: l.url.clone(),
                clicks: clamp(l.clicks),
                unique_clicks: clamp(l.unique_clicks),
            })
            .collect()
    }

    /// Countries of subscribers with a human open or click (from the client
    /// IP at the time of the event).
    async fn top_countries(
        &self,
        #[graphql(default = 10)] first: Option<i32>,
    ) -> Vec<CountryCount> {
        self.summary
            .countries
            .iter()
            .take(first.unwrap_or(10).clamp(0, 300) as usize)
            .map(|(c, n)| CountryCount {
                country: c.clone(),
                count: clamp(*n),
            })
            .collect()
    }

    /// Regions (state/province) of human openers/clickers.
    async fn top_regions(&self, #[graphql(default = 10)] first: Option<i32>) -> Vec<LocationCount> {
        locations(&self.summary.regions, first, 10)
    }

    /// Cities of human openers/clickers.
    async fn top_cities(&self, #[graphql(default = 10)] first: Option<i32>) -> Vec<LocationCount> {
        locations(&self.summary.cities, first, 10)
    }

    /// Attribution to show with location data (required by the DB-IP Lite
    /// license); null when no GeoIP database is loaded.
    async fn geo_attribution(&self) -> Option<&'static str> {
        crate::services::geo::attribution()
    }

    async fn timeline(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "Some(TimelineBucket::Hour)")] bucket: Option<TimelineBucket>,
    ) -> Result<Vec<TimelinePoint>> {
        let bucket = match bucket.unwrap_or(TimelineBucket::Hour) {
            TimelineBucket::Hour => svc::Bucket::Hour,
            TimelineBucket::Day => svc::Bucket::Day,
        };
        Ok(svc::timeline(db(ctx), actor(ctx)?, self.source, bucket)
            .await?
            .into_iter()
            .filter_map(|p| {
                Some(TimelinePoint {
                    at: ts(p.at)?,
                    opens: clamp(p.opens),
                    clicks: clamp(p.clicks),
                })
            })
            .collect())
    }

    async fn unsubscribed_subscribers(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<RecipientActivity>> {
        self.recipient_conn(
            ctx,
            RecipientKind::Unsubscribed,
            Args::new(after, before, first, last),
        )
        .await
    }

    async fn bounced_subscribers(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<RecipientActivity>> {
        self.recipient_conn(
            ctx,
            RecipientKind::Bounced,
            Args::new(after, before, first, last),
        )
        .await
    }

    async fn complained_subscribers(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<RecipientActivity>> {
        self.recipient_conn(
            ctx,
            RecipientKind::Complained,
            Args::new(after, before, first, last),
        )
        .await
    }

    // ── Delivery tracking and analytics ──

    // Header facts.

    async fn title(&self) -> &str {
        &self.summary.header.title
    }

    async fn subject(&self) -> &str {
        &self.summary.header.subject
    }

    /// Null for autoresponder emails (sent continuously).
    async fn sent_at(&self) -> Option<DateTime<Utc>> {
        self.summary.header.sent_at.and_then(ts)
    }

    async fn from_name(&self) -> Option<&str> {
        self.summary.header.from_name.as_deref()
    }

    async fn from_email(&self) -> Option<&str> {
        self.summary.header.from_email.as_deref()
    }

    /// False for plain-text emails: there is no tracking pixel, so open and
    /// click-to-open rates are not meaningful.
    async fn opens_tracked(&self) -> bool {
        !self.summary.header.opens_untracked
    }

    /// Audience lists (the autoresponder's list for autoresponder emails).
    async fn lists(&self) -> Vec<ReportAudienceList> {
        self.summary
            .header
            .lists
            .iter()
            .map(|(id, name)| ReportAudienceList {
                id: OpaqueId::new(*id),
                name: name.clone(),
            })
            .collect()
    }

    async fn segments(&self) -> Vec<ReportAudienceSegment> {
        self.summary
            .header
            .segments
            .iter()
            .map(|(id, name)| ReportAudienceSegment {
                id: OpaqueId::new(*id),
                name: name.clone(),
            })
            .collect()
    }

    // Counts.

    /// Messages handed to the provider.
    async fn sent(&self) -> i32 {
        clamp(self.summary.sent())
    }

    /// Delivered (SES delivery events when available, else sent − bounced).
    async fn delivered(&self) -> i32 {
        clamp(self.summary.delivered())
    }

    /// Whether delivered/bounced/complained come from provider events.
    async fn delivery_tracked(&self) -> bool {
        self.summary.delivery_tracked()
    }

    /// Delivered − unique human opens.
    async fn unopened(&self) -> i32 {
        clamp(self.summary.unopened())
    }

    /// Unique human clickers (same as `uniqueClickers`).
    async fn unique_clicks(&self) -> i32 {
        clamp(self.summary.unique_clickers)
    }

    /// Opens flagged as bots or Apple Mail Privacy Protection (excluded
    /// from every other open number).
    async fn machine_opens(&self) -> i32 {
        clamp(self.summary.machine_opens)
    }

    /// Clicks flagged as bots / link scanners.
    async fn machine_clicks(&self) -> i32 {
        clamp(self.summary.machine_clicks)
    }

    async fn bounced_hard(&self) -> i32 {
        clamp(self.summary.bounced_hard)
    }

    async fn bounced_soft(&self) -> i32 {
        clamp(self.summary.bounced_soft)
    }

    /// Rejected by the provider (SES Reject / Rendering Failure).
    async fn rejected(&self) -> i32 {
        clamp(self.summary.delivery.rejected)
    }

    // Rates (0..1). Engagement rates are relative to delivered.

    async fn delivery_rate(&self) -> f64 {
        self.summary.rates().delivery_rate
    }

    async fn bounce_rate(&self) -> f64 {
        self.summary.rates().bounce_rate
    }

    async fn complaint_rate(&self) -> f64 {
        self.summary.rates().complaint_rate
    }

    async fn unsubscribe_rate(&self) -> f64 {
        self.summary.rates().unsubscribe_rate
    }

    async fn open_rate(&self) -> f64 {
        self.summary.rates().open_rate
    }

    async fn click_rate(&self) -> f64 {
        self.summary.rates().click_rate
    }

    async fn click_to_open_rate(&self) -> f64 {
        self.summary.rates().click_to_open_rate
    }

    /// Campaign health score, 0–100 (see `scoreBreakdown`).
    async fn score(&self) -> i32 {
        self.summary.score().value
    }

    async fn score_breakdown(&self) -> Vec<ScoreFactor> {
        self.summary
            .score()
            .factors
            .into_iter()
            .map(|f| ScoreFactor {
                label: f.label.to_string(),
                impact: f.impact,
                value: f.value,
            })
            .collect()
    }

    // Breakdowns.

    async fn devices(&self) -> Vec<DeviceCount> {
        self.summary
            .devices
            .iter()
            .map(|(k, n)| DeviceCount {
                kind: (*k).into(),
                count: clamp(*n),
            })
            .collect()
    }

    async fn clients(&self) -> Vec<ClientCount> {
        self.summary
            .clients
            .iter()
            .map(|(name, n)| ClientCount {
                name: name.clone(),
                count: clamp(*n),
            })
            .collect()
    }

    /// Every tracked link with human click counts, most clicked first.
    async fn links(
        &self,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<ReportLink>> {
        let source = self.source;
        paginate(Args::new(after, before, first, last), |page| async move {
            Ok(svc::link_page(&self.summary, page).map(|link| ReportLink { source, link }))
        })
        .await
    }

    // Recipient activity.

    /// Subscribers who opened, by first open.
    async fn opened(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        #[graphql(default = false)] include_machine: bool,
    ) -> Result<Conn<RecipientEngagement>> {
        activity_conn(
            ctx,
            self.source,
            svc::Activity::Opened,
            include_machine,
            Args::new(after, before, first, last),
        )
        .await
    }

    /// Subscribers who clicked (optionally one link), by first click.
    #[allow(clippy::too_many_arguments)]
    async fn clicked(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        link_id: Option<OpaqueId<LinkTag>>,
        #[graphql(default = false)] include_machine: bool,
    ) -> Result<Conn<RecipientEngagement>> {
        activity_conn(
            ctx,
            self.source,
            svc::Activity::Clicked(link_id.map(|l| l.raw())),
            include_machine,
            Args::new(after, before, first, last),
        )
        .await
    }

    /// Delivered recipients (SES delivery events; includes complainers).
    async fn delivered_recipients(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<DeliveryRecipient>> {
        delivery_conn(
            ctx,
            self.source,
            deliveries::DeliveryFilter::Delivered,
            Args::new(after, before, first, last),
        )
        .await
    }

    /// Recipients whose message bounced (attributed to this email).
    async fn bounced_recipients(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<DeliveryRecipient>> {
        delivery_conn(
            ctx,
            self.source,
            deliveries::DeliveryFilter::Bounced,
            Args::new(after, before, first, last),
        )
        .await
    }

    /// Recipients who complained about this email.
    async fn complained_recipients(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
    ) -> Result<Conn<DeliveryRecipient>> {
        delivery_conn(
            ctx,
            self.source,
            deliveries::DeliveryFilter::Complained,
            Args::new(after, before, first, last),
        )
        .await
    }
}

// ── Delivery analytics (be-delivery) ────────────────────────────────────────

#[derive(SimpleObject)]
pub struct ReportAudienceList {
    pub id: OpaqueId<ListTag>,
    pub name: String,
}

#[derive(SimpleObject)]
pub struct ReportAudienceSegment {
    pub id: OpaqueId<SegmentTag>,
    pub name: String,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum DeviceKind {
    Desktop,
    Mobile,
    Tablet,
    Unknown,
}

impl From<DeviceSvc> for DeviceKind {
    fn from(d: DeviceSvc) -> Self {
        match d {
            DeviceSvc::Desktop => Self::Desktop,
            DeviceSvc::Mobile => Self::Mobile,
            DeviceSvc::Tablet => Self::Tablet,
            DeviceSvc::Unknown => Self::Unknown,
        }
    }
}

#[derive(SimpleObject)]
pub struct DeviceCount {
    pub kind: DeviceKind,
    /// Unique human openers/clickers seen on this device kind.
    pub count: i32,
}

#[derive(SimpleObject)]
pub struct ClientCount {
    /// Mail client or browser (`Apple Mail`, `Gmail`, `Outlook`, `Chrome`, …).
    pub name: String,
    pub count: i32,
}

#[derive(SimpleObject)]
pub struct ScoreFactor {
    pub label: String,
    /// Signed points this factor adds to (or removes from) the score.
    pub impact: f64,
    /// The underlying rate, 0..1.
    pub value: f64,
}

/// A subscriber's opens or clicks on one email.
#[derive(SimpleObject)]
pub struct RecipientEngagement {
    pub subscriber_id: OpaqueId<SubscriberTag>,
    pub email: String,
    pub name: Option<String>,
    pub first_at: Option<DateTime<Utc>>,
    pub last_at: Option<DateTime<Utc>>,
    /// Number of events.
    pub count: i32,
}

impl From<svc::ActivityRow> for RecipientEngagement {
    fn from(r: svc::ActivityRow) -> Self {
        Self {
            subscriber_id: OpaqueId::new(r.subscriber_id),
            email: r.email,
            name: r.name,
            first_at: ts(r.first_at),
            last_at: ts(r.last_at),
            count: clamp(r.count),
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum BounceKind {
    Hard,
    Soft,
}

/// A recipient by delivery status (from SES events).
#[derive(SimpleObject)]
pub struct DeliveryRecipient {
    pub subscriber_id: OpaqueId<SubscriberTag>,
    pub email: String,
    pub name: Option<String>,
    /// Time of the latest status change.
    pub at: Option<DateTime<Utc>>,
    /// Provider diagnostic (SMTP response, bounce reason, feedback type).
    pub detail: Option<String>,
    pub bounce_type: Option<BounceKind>,
}

impl From<deliveries::DeliveryRecipient> for DeliveryRecipient {
    fn from(r: deliveries::DeliveryRecipient) -> Self {
        Self {
            subscriber_id: OpaqueId::new(r.subscriber_id),
            email: r.email,
            name: r.name,
            at: ts(r.at),
            detail: r.detail,
            bounce_type: match r.bounce_type.as_deref() {
                Some("hard") => Some(BounceKind::Hard),
                Some("soft") => Some(BounceKind::Soft),
                _ => None,
            },
        }
    }
}

/// One tracked link of the email, with human click counts.
pub struct ReportLink {
    source: ReportSource,
    link: svc::LinkClicks,
}

#[Object]
impl ReportLink {
    async fn id(&self) -> OpaqueId<LinkTag> {
        OpaqueId::new(self.link.link_id)
    }

    async fn url(&self) -> &str {
        &self.link.url
    }

    async fn unique_clicks(&self) -> i32 {
        clamp(self.link.unique_clicks)
    }

    async fn total_clicks(&self) -> i32 {
        clamp(self.link.clicks)
    }

    /// Subscribers who clicked this link.
    #[allow(clippy::too_many_arguments)]
    async fn clickers(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
        last: Option<i32>,
        before: Option<String>,
        #[graphql(default = false)] include_machine: bool,
    ) -> Result<Conn<RecipientEngagement>> {
        activity_conn(
            ctx,
            self.source,
            svc::Activity::Clicked(Some(self.link.link_id)),
            include_machine,
            Args::new(after, before, first, last),
        )
        .await
    }
}

async fn activity_conn(
    ctx: &Context<'_>,
    source: ReportSource,
    what: svc::Activity,
    include_machine: bool,
    args: Args,
) -> Result<Conn<RecipientEngagement>> {
    let (db, actor) = (db(ctx), actor(ctx)?);
    paginate(args, |page| async move {
        Ok(
            svc::activity(db, actor, source, what, include_machine, page)
                .await?
                .map(RecipientEngagement::from),
        )
    })
    .await
}

async fn delivery_conn(
    ctx: &Context<'_>,
    source: ReportSource,
    filter: deliveries::DeliveryFilter,
    args: Args,
) -> Result<Conn<DeliveryRecipient>> {
    let (db, actor) = (db(ctx), actor(ctx)?);
    paginate(args, |page| async move {
        Ok(svc::delivery_recipients(db, actor, source, filter, page)
            .await?
            .map(DeliveryRecipient::from))
    })
    .await
}
