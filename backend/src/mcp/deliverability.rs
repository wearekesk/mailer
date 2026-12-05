//! Deliverability tools: suppression list and blocked domains.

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
use crate::database::entities::{blocked_domains, suppression_list};
use crate::services::deliverability as svc;
use crate::services::pagination::{DEFAULT_PAGE, PageRequest};
use crate::utils::opaque_id::{BlockedDomain, Brand, OpaqueId, Suppression};

fn added_at(ts: Option<i64>) -> Option<String> {
    ts.filter(|t| *t > 0)
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.to_rfc3339())
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SuppressionOut {
    pub id: OpaqueId<Suppression>,
    pub email: String,
    /// RFC 3339 timestamp.
    pub created_at: Option<String>,
    pub block_attempts: i32,
}

impl From<suppression_list::Model> for SuppressionOut {
    fn from(r: suppression_list::Model) -> Self {
        Self {
            id: OpaqueId::new(r.id),
            email: r.email.unwrap_or_default(),
            created_at: added_at(r.timestamp),
            block_attempts: r.block_attempts.unwrap_or(0),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BlockedDomainOut {
    pub id: OpaqueId<BlockedDomain>,
    pub domain: String,
    /// RFC 3339 timestamp.
    pub created_at: Option<String>,
    pub block_attempts: i32,
}

impl From<blocked_domains::Model> for BlockedDomainOut {
    fn from(r: blocked_domains::Model) -> Self {
        Self {
            id: OpaqueId::new(r.id),
            domain: r.domain.unwrap_or_default(),
            created_at: added_at(r.timestamp),
            block_attempts: r.block_attempts.unwrap_or(0),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SuppressionList {
    pub suppressions: Vec<SuppressionOut>,
    /// Total matching entries (all pages).
    pub total: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BlockedDomainList {
    pub blocked_domains: Vec<BlockedDomainOut>,
    /// Total matching entries (all pages).
    pub total: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Affected {
    /// Rows added or removed.
    pub affected: u64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArgs {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
    /// Case-insensitive substring filter.
    pub search: Option<String>,
    /// Rows to skip (default 0).
    pub offset: Option<u64>,
    /// Page size (default 50, max 500).
    pub limit: Option<u64>,
}

impl ListArgs {
    fn page(&self) -> PageRequest {
        PageRequest::new(self.offset.unwrap_or(0), self.limit.unwrap_or(DEFAULT_PAGE))
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrandArg {
    /// Opaque brand id.
    pub brand_id: OpaqueId<Brand>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddSuppressionArgs {
    pub brand_id: OpaqueId<Brand>,
    /// Email address to suppress.
    pub email: Option<String>,
    /// Several addresses at once (combined with `email`).
    #[serde(default)]
    pub emails: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddBlockedDomainArgs {
    pub brand_id: OpaqueId<Brand>,
    /// Domain to block, e.g. `spammer.com`.
    pub domain: Option<String>,
    /// Several domains at once (combined with `domain`).
    #[serde(default)]
    pub domains: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SuppressionArg {
    /// Opaque suppression entry id.
    pub suppression_id: OpaqueId<Suppression>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BlockedDomainArg {
    /// Opaque blocked-domain entry id.
    pub blocked_domain_id: OpaqueId<BlockedDomain>,
}

fn combine(one: Option<String>, many: Vec<String>) -> Vec<String> {
    one.into_iter().chain(many).collect()
}

#[tool_router(router = deliverability_router, vis = "pub(crate)")]
impl MailerMcpServer {
    #[tool(
        name = "list_suppression",
        description = "List a brand's suppression list (emails that are never sent to), newest first.",
        title = "List suppression",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_suppression(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListArgs>,
    ) -> Result<Json<SuppressionList>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list_suppressions(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            a.search.as_deref(),
            a.page(),
        )
        .await
        .map_err(err)?;
        Ok(Json(SuppressionList {
            total: page.total,
            suppressions: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "add_suppression",
        description = "Add one or more emails to a brand's suppression list. Existing entries are skipped.",
        title = "Add suppression",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn add_suppression(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AddSuppressionArgs>,
    ) -> Result<Json<Affected>, ErrorData> {
        let actor = actor(&parts)?;
        let affected = svc::add_suppressions(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            &combine(a.email, a.emails),
        )
        .await
        .map_err(err)?;
        Ok(Json(Affected { affected }))
    }

    #[tool(
        name = "delete_suppression",
        description = "Remove one entry from a suppression list.",
        title = "Delete suppression",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_suppression(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<SuppressionArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete_suppression(&self.state.db, &actor, a.suppression_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "clear_suppression_list",
        description = "Remove every entry from a brand's suppression list.",
        title = "Clear suppression list",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn clear_suppression_list(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<Affected>, ErrorData> {
        let actor = actor(&parts)?;
        let affected = svc::clear_suppressions(&self.state.db, &actor, a.brand_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Affected { affected }))
    }

    #[tool(
        name = "list_blocked_domains",
        description = "List a brand's blocked signup domains, newest first.",
        title = "List blocked domains",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn list_blocked_domains(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<ListArgs>,
    ) -> Result<Json<BlockedDomainList>, ErrorData> {
        let actor = actor(&parts)?;
        let page = svc::list_blocked_domains(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            a.search.as_deref(),
            a.page(),
        )
        .await
        .map_err(err)?;
        Ok(Json(BlockedDomainList {
            total: page.total,
            blocked_domains: page.items.into_iter().map(Into::into).collect(),
        }))
    }

    #[tool(
        name = "add_blocked_domain",
        description = "Block one or more signup domains for a brand. Existing entries are skipped.",
        title = "Add blocked domain",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn add_blocked_domain(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<AddBlockedDomainArgs>,
    ) -> Result<Json<Affected>, ErrorData> {
        let actor = actor(&parts)?;
        let affected = svc::add_blocked_domains(
            &self.state.db,
            &actor,
            a.brand_id.raw(),
            &combine(a.domain, a.domains),
        )
        .await
        .map_err(err)?;
        Ok(Json(Affected { affected }))
    }

    #[tool(
        name = "delete_blocked_domain",
        description = "Unblock one domain entry.",
        title = "Delete blocked domain",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn delete_blocked_domain(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BlockedDomainArg>,
    ) -> Result<Json<Ack>, ErrorData> {
        let actor = actor(&parts)?;
        svc::delete_blocked_domain(&self.state.db, &actor, a.blocked_domain_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Ack::ok()))
    }

    #[tool(
        name = "clear_blocked_domains",
        description = "Remove every blocked domain of a brand.",
        title = "Clear blocked domains",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    pub async fn clear_blocked_domains(
        &self,
        parts: Extension<http::request::Parts>,
        Parameters(a): Parameters<BrandArg>,
    ) -> Result<Json<Affected>, ErrorData> {
        let actor = actor(&parts)?;
        let affected = svc::clear_blocked_domains(&self.state.db, &actor, a.brand_id.raw())
            .await
            .map_err(err)?;
        Ok(Json(Affected { affected }))
    }
}
