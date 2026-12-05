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
use crate::utils::opaque_id::{AresEmail, Campaign, OpaqueId};

#[derive(Debug, Serialize, JsonSchema)]
pub struct LinkStat {
    pub url: String,
    pub clicks: i64,
    pub unique_clicks: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CountryStat {
    /// ISO 3166-1 alpha-2, `??` when unknown.
    pub country: String,
    pub opens: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportOut {
    pub recipients: i64,
    pub to_send: i64,
    pub unique_opens: i64,
    pub total_opens: i64,
    pub unique_clickers: i64,
    pub total_clicks: i64,
    /// 0..1
    pub open_rate: f64,
    /// 0..1
    pub click_rate: f64,
    pub unsubscribed: i64,
    pub bounced: i64,
    pub complained: i64,
    /// Top 20 links by clicks.
    pub top_links: Vec<LinkStat>,
    /// Top 10 countries by opens.
    pub top_countries: Vec<CountryStat>,
}

impl From<ReportSummary> for ReportOut {
    fn from(r: ReportSummary) -> Self {
        Self {
            open_rate: r.rate(r.unique_opens),
            click_rate: r.rate(r.unique_clickers),
            recipients: r.recipients,
            to_send: r.to_send,
            unique_opens: r.unique_opens,
            total_opens: r.total_opens,
            unique_clickers: r.unique_clickers,
            total_clicks: r.total_clicks,
            unsubscribed: r.unsubscribed,
            bounced: r.bounced,
            complained: r.complained,
            top_links: r
                .links
                .into_iter()
                .take(20)
                .map(|l| LinkStat {
                    url: l.url,
                    clicks: l.clicks,
                    unique_clicks: l.unique_clicks,
                })
                .collect(),
            top_countries: r
                .countries
                .into_iter()
                .take(10)
                .map(|(country, opens)| CountryStat { country, opens })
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
        description = "Campaign performance: recipients, opens, clicks, rates, unsubscribes, bounces, complaints, top links and countries.",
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
