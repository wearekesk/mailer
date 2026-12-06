//! Brand tools.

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
use super::common::{Ack, actor, err};
use crate::database::entities::apps;
use crate::services::brands as svc;
use crate::services::pagination::PageRequest;
use crate::utils::opaque_id::{Brand, OpaqueId};

#[derive(Debug, Serialize, JsonSchema)]
pub struct BrandOut {
    pub id: OpaqueId<Brand>,
    pub name: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    pub query_string: Option<String>,
    pub track_opens: bool,
    pub track_clicks: bool,
    pub default_double_opt_in: bool,
    pub logo_url: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<String>,
    /// smtp | ses (Amazon SES v2 API)
    pub send_method: String,
    pub ses_configuration_set: Option<String>,
    /// Monthly sending quota; null = unlimited.
    pub allocated_quota: Option<i32>,
    pub used_quota: i32,
}

impl From<apps::Model> for BrandOut {
    fn from(b: apps::Model) -> Self {
        let q = svc::quota(&b);
        Self {
            id: OpaqueId::new(b.id),
            logo_url: svc::logo_url(&b),
            name: b.app_name.unwrap_or_default(),
            from_name: b.from_name,
            from_email: b.from_email,
            reply_to: b.reply_to,
            query_string: b.query_string,
            track_opens: b.opens_tracking.unwrap_or(1) == 1,
            track_clicks: b.links_tracking.unwrap_or(1) == 1,
            default_double_opt_in: b.opt_in.unwrap_or(0) == 1,
            smtp_host: b.smtp_host,
            smtp_port: b.smtp_port,
            send_method: if b.send_method == crate::services::mailer::SEND_METHOD_SES {
                "ses".into()
            } else {
                "smtp".into()
            },
            ses_configuration_set: b.ses_configuration_set,
            allocated_quota: q.allocated,
            used_quota: q.used,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BrandList {
    pub brands: Vec<BrandOut>,
    pub total: u64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListBrandsArgs {
    /// Optional case-insensitive name filter.
    pub search: Option<String>,
    /// Rows to skip (default 0).
    pub offset: Option<u64>,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrandArg {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrandFields {
    pub name: String,
    pub from_name: Option<String>,
    pub from_email: Option<String>,
    pub reply_to: Option<String>,
    /// UTM query string appended to links.
    pub query_string: Option<String>,
    pub track_opens: Option<bool>,
    pub track_clicks: Option<bool>,
    /// New lists default to double opt-in.
    pub default_double_opt_in: Option<bool>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<i32>,
    /// "none", "ssl" or "tls".
    pub smtp_security: Option<String>,
    pub smtp_username: Option<String>,
    /// Omit to keep the stored password.
    pub smtp_password: Option<String>,
    /// Monthly quota (account owner only); -1 = unlimited. Omit to keep
    /// the stored value (unlimited for new brands).
    pub allocated_quota: Option<i32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateBrandArgs {
    pub brand_id: OpaqueId<Brand>,
    #[serde(flatten)]
    pub fields: BrandFields,
}

impl From<BrandFields> for svc::BrandInput {
    fn from(f: BrandFields) -> Self {
        let smtp_given = f.smtp_host.is_some()
            || f.smtp_port.is_some()
            || f.smtp_security.is_some()
            || f.smtp_username.is_some()
            || f.smtp_password.is_some();
        Self {
            name: f.name,
            from_name: f.from_name,
            from_email: f.from_email,
            reply_to: f.reply_to,
            query_string: f.query_string,
            track_opens: f.track_opens,
            track_clicks: f.track_clicks,
            default_double_opt_in: f.default_double_opt_in,
            smtp: smtp_given.then(|| svc::SmtpInput {
                host: f.smtp_host,
                port: f.smtp_port,
                security: f
                    .smtp_security
                    .map(|s| svc::SmtpSecurity::from_db(Some(&s))),
                username: f.smtp_username,
                password: f.smtp_password,
            }),
            allocated_quota: f.allocated_quota.map(Some),
            ..Default::default()
        }
    }
}

#[tool_router(router = brands_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_brands",
        description = "List the brands you can access (paginated).",
        title = "List brands",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_brands(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListBrandsArgs>,
    ) -> Result<Json<BrandList>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list(
            &self.state.db,
            &actor,
            a.search.as_deref(),
            PageRequest::new(a.offset.unwrap_or(0), a.limit.unwrap_or(50)),
        )
        .await
        .map_err(err)?;
        Ok(Json(BrandList {
            total: page.total,
            brands: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "get_brand",
        description = "Get a brand's settings.",
        title = "Get brand",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn get_brand(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<BrandOut>, ErrorData> {
        let actor = actor(&parts)?;
        let b = svc::get(&self.state.db, &actor, a.brand_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(b.into()))
    }

    #[tool(
        name = "create_brand",
        description = "Create a brand (main account only).",
        title = "Create brand",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn create_brand(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandFields>,
    ) -> Result<Json<BrandOut>, ErrorData> {
        let actor = actor(&parts)?;
        let b = svc::create(&self.state.db, &actor, a.into())
            .await
            .map_err(err)?;
        Ok(Json(b.into()))
    }

    #[tool(
        name = "update_brand",
        description = "Update a brand. String fields replace stored values (omitted = cleared); omitted booleans, SMTP and password are kept.",
        title = "Update brand",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn update_brand(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<UpdateBrandArgs>,
    ) -> Result<Json<BrandOut>, ErrorData> {
        let actor = actor(&parts)?;
        let b = svc::update(&self.state.db, &actor, a.brand_id.raw(), a.fields.into())
            .await
            .map_err(err)?;
        Ok(Json(b.into()))
    }

    #[tool(
        name = "duplicate_brand",
        description = "Copy a brand's settings into a new brand named '<name> (copy)'.",
        title = "Duplicate brand",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    pub async fn duplicate_brand(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<BrandOut>, ErrorData> {
        let actor = actor(&parts)?;
        let b = svc::duplicate(&self.state.db, &actor, a.brand_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(b.into()))
    }

    #[tool(
        name = "delete_brand",
        description = "Permanently delete a brand and everything in it (lists, subscribers, campaigns, templates, …).",
        title = "Delete brand",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_brand(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete(
            &self.state.db,
            &actor,
            &self.state.config.uploads_dir,
            a.brand_id.raw(),
        )
        .await
        .map_err(err)?;
        Ok(Json(Ack::ok()))
    }
}
