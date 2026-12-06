//! GraphQL API (async-graphql 8) at `POST /graphql`.
//!
//! The single entry point for the Next.js app and API clients. Resolvers are
//! thin: they decode ids, call the authorized service layer with the request
//! [`Actor`](crate::auth::Actor), and map models to GraphQL types. Errors are
//! plain `AppError`s (`?`); the handler rewrites them into public messages
//! with a stable `extensions.code`.

pub mod connection;
pub mod context;
pub mod scalars;

pub mod common;
pub mod upload;

pub mod account;
pub mod autoresponders;
pub mod brands;
pub mod deliverability;
pub mod lists;
pub mod personalization;
pub mod public;
pub mod rules;
pub mod search;
pub mod segments;
pub mod subscribers;
pub mod templates;

pub mod campaigns;
pub mod content_versions;
pub mod reports;

use async_graphql::{
    ErrorExtensionValues, MergedObject, MergedSubscription, Schema, ServerError, Value,
    http::GraphiQLSource,
};
use poem::{
    Body, IntoResponse, Request, Response, handler,
    http::{StatusCode, header},
    web::{Data, Html},
};

use crate::AppState;
use crate::auth::request::{check_csrf, cookie_value, origin_of, resolve_actor};
use crate::auth::sessions::{ClientInfo, PRE_2FA_COOKIE, SESSION_COOKIE};
use crate::utils::errors::AppError;
use context::RequestCtx;

#[derive(MergedObject, Default)]
pub struct Query(
    account::AccountQuery,
    templates::TemplatesQuery,
    search::SearchQuery,
    brands::BrandsQuery,
    lists::ListsQuery,
    subscribers::SubscribersQuery,
    segments::SegmentsQuery,
    public::PublicQuery,
    campaigns::CampaignsQuery,
    autoresponders::AutorespondersQuery,
    personalization::PersonalizationQuery,
    content_versions::ContentVersionsQuery,
);

#[derive(MergedObject, Default)]
pub struct Mutation(
    account::AccountMutation,
    templates::TemplatesMutation,
    rules::RulesMutation,
    deliverability::DeliverabilityMutation,
    brands::BrandsMutation,
    lists::ListsMutation,
    subscribers::SubscribersMutation,
    segments::SegmentsMutation,
    public::PublicMutation,
    campaigns::CampaignsMutation,
    autoresponders::AutorespondersMutation,
    content_versions::ContentVersionsMutation,
);

#[derive(MergedSubscription, Default)]
pub struct Subscription(campaigns::CampaignsSubscription);

pub type AppSchema = Schema<Query, Mutation, Subscription>;

/// Build the schema. `state` is attached as schema data.
pub fn build_schema(state: Option<AppState>) -> AppSchema {
    let mut b = Schema::build(
        Query::default(),
        Mutation::default(),
        Subscription::default(),
    )
    .limit_depth(16)
    .limit_complexity(5_000)
    .limit_recursive_depth(32)
    .limit_directives(16)
    .extension(SanitizeErrors);
    if let Some(state) = state {
        b = b.data(state);
    }
    b.finish()
}

fn dev_mode() -> bool {
    std::env::var("APP_ENV")
        .map(|v| v == "dev")
        .unwrap_or(false)
}

/// Origins allowed to make cookie-authenticated requests.
pub fn allowed_origins(state: &AppState) -> Vec<String> {
    let mut v: Vec<String> = [
        Some(state.config.app_url.as_str()),
        state.config.frontend_url.as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter_map(origin_of)
    .collect();
    v.dedup();
    v
}

/// `GET /graphql` — GraphiQL in development only.
#[handler]
pub async fn graphiql() -> Response {
    if dev_mode() {
        Html(GraphiQLSource::build().endpoint("/graphql").finish()).into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

/// `POST /graphql`.
#[handler]
pub async fn graphql_handler(
    req: &Request,
    body: Body,
    schema: Data<&AppSchema>,
    state: Data<&AppState>,
) -> Response {
    let headers = req.headers();
    if let Err(e) = check_csrf(req.method(), headers, &allowed_origins(&state)) {
        return error_response(StatusCode::FORBIDDEN, &e);
    }
    let actor = match resolve_actor(&state.db, headers).await {
        Ok(a) => a,
        Err(e @ AppError::Unauthorized) => return error_response(StatusCode::UNAUTHORIZED, &e),
        Err(e) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let gql_req = match async_graphql::http::receive_batch_body(
        content_type,
        tokio_util::compat::TokioAsyncReadCompatExt::compat(body.into_async_read()),
        async_graphql::http::MultipartOptions::default()
            .max_file_size(5 * 1024 * 1024)
            .max_num_files(10),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                &AppError::BadRequest(e.to_string()),
            );
        }
    };

    let ctx = RequestCtx {
        actor,
        client: ClientInfo {
            ip: client_ip(req),
            user_agent: headers
                .get(header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string),
        },
        session_token: cookie_value(headers, SESSION_COOKIE),
        pre_2fa_token: cookie_value(headers, PRE_2FA_COOKIE),
        secure_cookies: state.config.app_url.starts_with("https://"),
    };
    let gql_req = gql_req.data(ctx);

    // Errors are sanitized by the `SanitizeErrors` extension (all transports).
    let resp = schema.execute_batch(gql_req).await;
    async_graphql_poem::GraphQLBatchResponse(resp).into_response()
}

/// Client IP: first `X-Forwarded-For` hop (set by the Next.js proxy), else
/// the socket address.
pub fn client_ip(req: &Request) -> Option<String> {
    req.headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            req.remote_addr()
                .as_socket_addr()
                .map(|a| a.ip().to_string())
        })
}

/// Replace `AppError` messages with their public form and attach
/// `extensions.code` (+ `field` for validation errors).
/// Schema extension applying [`sanitize_error`] to every operation's errors,
/// whether it arrives over HTTP or the WebSocket.
struct SanitizeErrors;

impl async_graphql::extensions::ExtensionFactory for SanitizeErrors {
    fn create(&self) -> std::sync::Arc<dyn async_graphql::extensions::Extension> {
        std::sync::Arc::new(SanitizeErrorsExt)
    }
}

struct SanitizeErrorsExt;

#[async_graphql::async_trait::async_trait]
impl async_graphql::extensions::Extension for SanitizeErrorsExt {
    async fn execute(
        &self,
        ctx: &async_graphql::extensions::ExtensionContext<'_>,
        operation_name: Option<&str>,
        next: async_graphql::extensions::NextExecute<'_>,
    ) -> async_graphql::Response {
        let mut resp = next.run(ctx, operation_name).await;
        resp.errors.iter_mut().for_each(sanitize_error);
        resp
    }
}

pub(crate) fn sanitize_error(err: &mut ServerError) {
    let Some(app) = err.source::<AppError>() else {
        // Parse/validation errors from async-graphql itself.
        let ext = err
            .extensions
            .get_or_insert_with(ErrorExtensionValues::default);
        if ext.get("code").is_none() {
            ext.set("code", "BAD_REQUEST");
        }
        return;
    };
    let code = app.code();
    let message = app.public_message();
    let field = match app {
        AppError::Validation { field, .. } => Some(field.clone()),
        _ => None,
    };
    err.message = message;
    let ext = err
        .extensions
        .get_or_insert_with(ErrorExtensionValues::default);
    ext.set("code", code);
    if let Some(f) = field {
        ext.set("field", Value::String(f));
    }
    if code == "RATE_LIMITED" {
        ext.set("retryAfter", 60);
    }
}

fn error_response(status: StatusCode, e: &AppError) -> Response {
    let body = serde_json::json!({
        "errors": [{ "message": e.public_message(), "extensions": { "code": e.code() } }]
    });
    Response::builder()
        .status(status)
        .content_type("application/json")
        .body(body.to_string())
}

/// `GET /graphql/ws` — GraphQL subscriptions over WebSocket
/// (`graphql-transport-ws` / `graphql-ws`).
///
/// Authentication: the session cookie (the `Origin` must then be one of
/// [`allowed_origins`] — browsers always send it on WebSocket upgrades, and
/// cookies would otherwise allow cross-site WebSocket hijacking), an
/// `X-Api-Key`/`Bearer` header, or `connection_init` payload `{ "apiKey" }`.
#[handler]
pub async fn graphql_ws(
    req: &Request,
    protocol: async_graphql_poem::GraphQLProtocol,
    websocket: poem::web::websocket::WebSocket,
    schema: Data<&AppSchema>,
    state: Data<&AppState>,
) -> Response {
    use crate::auth::request::{Credential, credential, user_by_api_key};
    use crate::auth::{Actor, ActorKind};

    let headers = req.headers();
    if matches!(credential(headers), Credential::Session(_)) {
        let origin = headers
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .map(|o| o.trim_end_matches('/').to_string());
        let ok = origin.is_some_and(|o| {
            allowed_origins(&state)
                .iter()
                .any(|a| a.trim_end_matches('/').eq_ignore_ascii_case(&o))
        });
        if !ok {
            return error_response(StatusCode::FORBIDDEN, &AppError::Forbidden);
        }
    }
    let actor = match resolve_actor(&state.db, headers).await {
        Ok(a) => a,
        Err(e @ AppError::Unauthorized) => return error_response(StatusCode::UNAUTHORIZED, &e),
        Err(e) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    let base = RequestCtx {
        actor,
        client: ClientInfo {
            ip: client_ip(req),
            user_agent: headers
                .get(header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string),
        },
        session_token: None,
        pre_2fa_token: None,
        secure_cookies: state.config.app_url.starts_with("https://"),
    };
    let schema = schema.clone();
    let db = state.db.clone();
    websocket
        .protocols(async_graphql::http::ALL_WEBSOCKET_PROTOCOLS)
        .on_upgrade(move |stream| {
            async_graphql_poem::GraphQLWebSocket::new(stream, schema, protocol)
                .on_connection_init(move |payload: serde_json::Value| async move {
                    let mut ctx = base;
                    if let Some(key) = payload.get("apiKey").and_then(|v| v.as_str()) {
                        let user = user_by_api_key(&db, key)
                            .await
                            .map_err(|_| async_graphql::Error::new("Internal server error"))?
                            .ok_or_else(|| async_graphql::Error::new("Invalid API key"))?;
                        let actor = Actor::from_user(&db, &user, ActorKind::ApiKey)
                            .await
                            .map_err(|_| async_graphql::Error::new("Invalid API key"))?;
                        ctx.actor = Some(actor);
                    }
                    let mut data = async_graphql::Data::default();
                    data.insert(ctx);
                    Ok(data)
                })
                .serve()
        })
        .into_response()
}
