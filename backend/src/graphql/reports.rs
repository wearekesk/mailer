//! Campaign / autoresponder-email reports (`CampaignReport`).

use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use chrono::{DateTime, TimeZone, Utc};

use super::connection::{Args, Conn, paginate};
use super::context::{actor, db};
use crate::services::reports::{self as svc, RecipientKind, ReportSource, ReportSummary};
use crate::utils::opaque_id::{OpaqueId, Subscriber as SubscriberTag};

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
    pub count: i32,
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
        clamp(self.summary.bounced)
    }

    async fn complained(&self) -> i32 {
        clamp(self.summary.complained)
    }

    async fn top_links(&self, #[graphql(default = 20)] first: Option<i32>) -> Vec<LinkClicks> {
        self.summary
            .links
            .iter()
            .take(first.unwrap_or(20).clamp(0, 500) as usize)
            .map(|l| LinkClicks {
                url: l.url.clone(),
                clicks: clamp(l.clicks),
                unique_clicks: clamp(l.unique_clicks),
            })
            .collect()
    }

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
}
