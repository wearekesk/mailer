//! Model Context Protocol (MCP) server for AI agents, mounted at `/v1/mcp`.
//!
//! Every tool authenticates through the request's API key: the
//! [`ApiKeyAuth`] middleware resolves the caller into an [`Actor`] and stores
//! it in the request extensions; tools read it back with [`actor`] and call
//! the same authorized service layer GraphQL uses. No tool touches the
//! database directly.
//!
//! Tools are grouped per domain, each module contributing its own
//! `#[tool_router(router = <domain>_router)]`; [`MailerMcpServer::new`]
//! merges them.

pub mod brands;
pub mod common;
pub mod deliverability;
pub mod forms;
pub mod lists;
pub mod personalization;
pub mod rules;
pub mod segments;
pub mod subscribers;
pub mod templates;

pub mod autoresponders;
pub mod campaigns;
pub mod delivery;
pub mod reports;

use std::sync::Arc;

use poem::{EndpointExt, IntoResponse, endpoint::TowerCompatExt};
use rmcp::{
    ServerHandler,
    handler::server::router::tool::ToolRouter,
    model::{Implementation, ServerCapabilities, ServerConfig},
    tool_handler,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};

use crate::AppState;
use crate::auth::request::resolve_actor;

#[derive(Clone)]
pub struct MailerMcpServer {
    pub(crate) state: AppState,
    tool_router: ToolRouter<Self>,
}

impl MailerMcpServer {
    pub fn new(state: AppState) -> Self {
        Self {
            state,
            tool_router: Self::templates_router()
                + Self::rules_router()
                + Self::deliverability_router()
                + Self::brands_router()
                + Self::lists_router()
                + Self::subscribers_router()
                + Self::segments_router()
                + Self::campaigns_router()
                + Self::reports_router()
                + Self::autoresponders_router()
                + Self::personalization_router()
                + Self::delivery_router()
                + Self::forms_router(),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for MailerMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mailer", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Manage Mailer email marketing: brands, lists, subscribers, campaigns, \
                 templates, segments, autoresponders, rules, forms and deliverability. All \
                 ids are opaque strings; pass ids returned by list/get tools back unchanged.",
            )
    }
}

/// Host names the MCP endpoint answers on: the ones rmcp allows by default
/// (loopback, for local development) plus the hosts of `APP_URL` and
/// `FRONTEND_URL`. rmcp refuses any other `Host` header with 403 as a guard
/// against DNS rebinding, so without the public host no remote client can
/// connect.
fn allowed_hosts(app_url: &str, frontend_url: Option<&str>) -> Vec<String> {
    let mut hosts = StreamableHttpServerConfig::default().allowed_hosts;
    for url in [Some(app_url), frontend_url].into_iter().flatten() {
        let Some(host) = url::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
        else {
            continue;
        };
        if !hosts.contains(&host) {
            hosts.push(host);
        }
    }
    hosts
}

/// Streamable-HTTP MCP service (sessions kept in memory).
pub fn create_mcp_service(
    state: AppState,
) -> StreamableHttpService<MailerMcpServer, LocalSessionManager> {
    let config = StreamableHttpServerConfig::default().with_allowed_hosts(allowed_hosts(
        &state.config.app_url,
        state.config.frontend_url.as_deref(),
    ));
    StreamableHttpService::new(
        move || Ok(MailerMcpServer::new(state.clone())),
        Arc::new(LocalSessionManager::default()),
        config,
    )
}

/// Poem endpoint: API-key authentication in front of the rmcp service.
pub fn mcp_endpoint(state: AppState) -> impl poem::Endpoint {
    create_mcp_service(state.clone())
        .compat()
        .with(ApiKeyAuth { state })
}

/// Middleware resolving the API key into an [`crate::auth::Actor`] stored in
/// the request extensions. Only API keys are accepted here (no cookies).
pub struct ApiKeyAuth {
    state: AppState,
}

impl<E: poem::Endpoint> poem::Middleware<E> for ApiKeyAuth {
    type Output = ApiKeyAuthEndpoint<E>;

    fn transform(&self, ep: E) -> Self::Output {
        ApiKeyAuthEndpoint {
            inner: ep,
            state: self.state.clone(),
        }
    }
}

pub struct ApiKeyAuthEndpoint<E> {
    inner: E,
    state: AppState,
}

impl<E: poem::Endpoint> poem::Endpoint for ApiKeyAuthEndpoint<E> {
    type Output = poem::Response;

    async fn call(&self, mut req: poem::Request) -> poem::Result<Self::Output> {
        use crate::auth::request::{Credential, credential};
        let unauthorized = |msg: &str| {
            poem::Response::builder()
                .status(poem::http::StatusCode::UNAUTHORIZED)
                .content_type("application/json")
                .body(serde_json::json!({ "error": msg }).to_string())
        };
        if !matches!(credential(req.headers()), Credential::ApiKey(_)) {
            return Ok(unauthorized("Missing X-Api-Key header"));
        }
        match resolve_actor(&self.state.db, req.headers()).await {
            Ok(Some(actor)) => {
                req.extensions_mut().insert(actor);
                Ok(self.inner.call(req).await?.into_response())
            }
            Ok(None) | Err(crate::utils::errors::AppError::Unauthorized) => {
                Ok(unauthorized("Invalid API key"))
            }
            Err(e) => {
                tracing::error!(error = %e, "MCP auth failed");
                Ok(poem::Response::builder()
                    .status(poem::http::StatusCode::INTERNAL_SERVER_ERROR)
                    .finish())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::allowed_hosts;

    #[test]
    fn public_hosts_are_allowed_next_to_loopback() {
        let hosts = allowed_hosts(
            "https://links.example.com",
            Some("https://app.example.com:8443/"),
        );
        assert!(hosts.iter().any(|h| h == "localhost"));
        assert!(hosts.iter().any(|h| h == "links.example.com"));
        assert!(hosts.iter().any(|h| h == "app.example.com"));
    }

    #[test]
    fn same_or_unparsable_urls_add_nothing_twice() {
        let base = allowed_hosts("http://localhost:8080", None).len();
        assert_eq!(
            allowed_hosts("http://localhost:8080", Some("not a url")).len(),
            base
        );
        assert_eq!(
            allowed_hosts("https://a.example", Some("https://a.example")).len(),
            base + 1
        );
    }
}
