//! Report tools.

use rmcp::{
    ErrorData,
    handler::server::{
        tool::Extension,
        wrapper::{Json, Parameters},
    },
    schemars::JsonSchema,
    tool, tool_router,
};
use serde::{Deserialize, Serialize};

use super::MailerMcpServer;
use super::common::{actor, err};
use crate::services::reports::{self as svc, ReportSource, ReportSummary};
use crate::utils::opaque_id::{AresEmail, Campaign, Link, List, OpaqueId, Segment};

#[derive(Debug, Serialize, JsonSchema)]
pub struct LinkStat {
    pub link_id: OpaqueId<Link>,
    pub url: String,
    /// Human clicks.
    pub clicks: i64,
    pub unique_clicks: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CountryStat {
    /// ISO 3166-1 alpha-2, `??` when unknown.
    pub country: String,
    /// Unique subscribers with a human open or click from this country.
    pub subscribers: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct NamedId<T> {
    pub id: T,
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BreakdownStat {
    /// Device kind (desktop | mobile | tablet | unknown) or client name.
    pub name: String,
    /// Unique human openers/clickers.
    pub count: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ScoreFactorOut {
    pub label: String,
    /// Signed points.
    pub impact: f64,
    /// Underlying rate, 0..1.
    pub value: f64,
}

/// Campaign / autoresponder-email report. Opens and clicks are human-only
/// (bots and Apple Mail Privacy Protection excluded, see `machine_*`);
/// engagement rates are relative to `delivered`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportOut {
    pub title: String,
    pub subject: String,
    /// RFC 3339; null for autoresponder emails.
    pub sent_at: Option<String>,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub lists: Vec<NamedId<OpaqueId<List>>>,
    pub segments: Vec<NamedId<OpaqueId<Segment>>>,
    /// Total targeted.
    pub recipients: i64,
    pub to_send: i64,
    /// Messages handed to the provider.
    pub sent: i64,
    /// From SES delivery events when `delivery_tracked`, else sent − bounced.
    pub delivered: i64,
    pub delivery_tracked: bool,
    /// Delivered − unique opens.
    pub unopened: i64,
    pub unique_opens: i64,
    pub total_opens: i64,
    pub unique_clickers: i64,
    pub total_clicks: i64,
    /// Opens from bots / Apple MPP proxies.
    pub machine_opens: i64,
    /// Clicks from bots / link scanners.
    pub machine_clicks: i64,
    pub unsubscribed: i64,
    pub bounced: i64,
    pub bounced_hard: i64,
    pub bounced_soft: i64,
    pub complained: i64,
    pub rejected: i64,
    /// 0..1
    pub delivery_rate: f64,
    /// 0..1
    pub open_rate: f64,
    /// 0..1
    pub click_rate: f64,
    /// 0..1
    pub click_to_open_rate: f64,
    /// 0..1
    pub bounce_rate: f64,
    /// 0..1
    pub complaint_rate: f64,
    /// 0..1
    pub unsubscribe_rate: f64,
    /// Campaign health score 0–100.
    pub score: i32,
    pub score_breakdown: Vec<ScoreFactorOut>,
    /// Top 20 links by human clicks.
    pub top_links: Vec<LinkStat>,
    /// Top 10 countries of human openers/clickers (unique subscribers).
    pub top_countries: Vec<CountryStat>,
    /// Top 10 regions of human openers/clickers.
    pub top_regions: Vec<BreakdownStat>,
    /// Top 10 cities of human openers/clickers.
    pub top_cities: Vec<BreakdownStat>,
    pub devices: Vec<BreakdownStat>,
    pub clients: Vec<BreakdownStat>,
}

impl From<ReportSummary> for ReportOut {
    fn from(r: ReportSummary) -> Self {
        let rates = r.rates();
        let score = r.score();
        Self {
            sent: r.sent(),
            delivered: r.delivered(),
            delivery_tracked: r.delivery_tracked(),
            unopened: r.unopened(),
            bounced: r.bounced(),
            rejected: r.delivery.rejected,
            delivery_rate: rates.delivery_rate,
            open_rate: rates.open_rate,
            click_rate: rates.click_rate,
            click_to_open_rate: rates.click_to_open_rate,
            bounce_rate: rates.bounce_rate,
            complaint_rate: rates.complaint_rate,
            unsubscribe_rate: rates.unsubscribe_rate,
            score: score.value,
            score_breakdown: score
                .factors
                .into_iter()
                .map(|f| ScoreFactorOut {
                    label: f.label.to_string(),
                    impact: f.impact,
                    value: f.value,
                })
                .collect(),
            title: r.header.title,
            subject: r.header.subject,
            sent_at: r
                .header
                .sent_at
                .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
                .map(|d| d.to_rfc3339()),
            from_name: r.header.from_name,
            from_email: r.header.from_email,
            lists: r
                .header
                .lists
                .into_iter()
                .map(|(id, name)| NamedId {
                    id: OpaqueId::new(id),
                    name,
                })
                .collect(),
            segments: r
                .header
                .segments
                .into_iter()
                .map(|(id, name)| NamedId {
                    id: OpaqueId::new(id),
                    name,
                })
                .collect(),
            recipients: r.recipients,
            to_send: r.to_send,
            unique_opens: r.unique_opens,
            total_opens: r.total_opens,
            unique_clickers: r.unique_clickers,
            total_clicks: r.total_clicks,
            machine_opens: r.machine_opens,
            machine_clicks: r.machine_clicks,
            unsubscribed: r.unsubscribed,
            bounced_hard: r.bounced_hard,
            bounced_soft: r.bounced_soft,
            complained: r.complained,
            top_links: r
                .links
                .into_iter()
                .filter(|l| l.clicks > 0)
                .take(20)
                .map(|l| LinkStat {
                    link_id: OpaqueId::new(l.link_id),
                    url: l.url,
                    clicks: l.clicks,
                    unique_clicks: l.unique_clicks,
                })
                .collect(),
            top_countries: r
                .countries
                .into_iter()
                .take(10)
                .map(|(country, subscribers)| CountryStat {
                    country,
                    subscribers,
                })
                .collect(),
            top_regions: r
                .regions
                .into_iter()
                .take(10)
                .map(|(name, count)| BreakdownStat { name, count })
                .collect(),
            top_cities: r
                .cities
                .into_iter()
                .take(10)
                .map(|(name, count)| BreakdownStat { name, count })
                .collect(),
            devices: r
                .devices
                .into_iter()
                .map(|(k, count)| BreakdownStat {
                    name: k.as_str().to_string(),
                    count,
                })
                .collect(),
            clients: r
                .clients
                .into_iter()
                .map(|(name, count)| BreakdownStat { name, count })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CampaignReportArgs {
    pub campaign_id: OpaqueId<Campaign>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AresReportArgs {
    pub autoresponder_email_id: OpaqueId<AresEmail>,
}

#[tool_router(router = reports_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "get_campaign_report",
        description = "Campaign performance: header facts (sent time, sender, lists, segments), sent/delivered/unopened, human opens and clicks (bots and Apple MPP reported separately as machine_*), unsubscribes, hard/soft bounces, complaints, delivery/open/click/click-to-open/bounce/complaint/unsubscribe rates (relative to delivered), a 0-100 health score with breakdown, top links, countries, regions, cities, devices and clients.",
        title = "Get campaign report",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_campaign_report(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<CampaignReportArgs>,
    ) -> Result<Json<ReportOut>, ErrorData> {
        let actor = actor(&parts)?;
        let r = svc::report(
            &self.state.db,
            &actor,
            ReportSource::Campaign(a.campaign_id.raw()),
        )
        .await
        .map_err(err)?;
        Ok(Json(r.into()))
    }

    #[tool(
        name = "get_autoresponder_email_report",
        description = "Performance of one autoresponder email (same metrics as get_campaign_report).",
        title = "Get autoresponder email report",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_autoresponder_email_report(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AresReportArgs>,
    ) -> Result<Json<ReportOut>, ErrorData> {
        let actor = actor(&parts)?;
        let r = svc::report(
            &self.state.db,
            &actor,
            ReportSource::AresEmail(a.autoresponder_email_id.raw()),
        )
        .await
        .map_err(err)?;
        Ok(Json(r.into()))
    }
}
