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
pub mod forms;
pub mod lists;
pub mod permissions;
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
pub mod ws;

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
use crate::auth::request::{
    check_csrf, cookie_value, origin_of, resolve_actor, resolve_actor_refreshing,
};
use crate::auth::sessions::{self, ClientInfo, PRE_2FA_COOKIE, SESSION_COOKIE};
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
    forms::FormsQuery,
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
    permissions::PermissionsMutation,
    forms::FormsMutation,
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
    crate::utils::config::is_dev()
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
    let (actor, refreshed_ttl) = match resolve_actor_refreshing(&state.db, headers).await {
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
    let session_token = ctx.session_token.clone();
    let secure = ctx.secure_cookies;
    let gql_req = gql_req.data(ctx);

    // Errors are sanitized by the `SanitizeErrors` extension (all transports).
    let resp = schema.execute_batch(gql_req).await;
    let mut response = async_graphql_poem::GraphQLBatchResponse(resp).into_response();

    // The session's expiry just slid forward: move the cookie's Max-Age with
    // it, unless this request already set the session cookie (login/logout).
    if let (Some(ttl), Some(token)) = (refreshed_ttl, session_token) {
        let prefix = format!("{SESSION_COOKIE}=");
        let already_set = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .any(|v| v.to_str().is_ok_and(|v| v.starts_with(&prefix)));
        if !already_set && let Ok(v) = sessions::cookie(SESSION_COOKIE, &token, ttl, secure).parse()
        {
            response.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    response
}

/// Client IP, honouring `X-Forwarded-For` only from trusted proxies (see
/// [`crate::utils::client_ip`]).
pub fn client_ip(req: &Request) -> Option<String> {
    crate::utils::client_ip::client_ip(req)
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

/// Whether a socket's credential still resolves to an actor: the
/// `connection_init` API key if one was sent, else the upgrade request's
/// session cookie or API key header. Anonymous sockets stay anonymous (and
/// valid) unless they were authenticated at connect time.
async fn still_valid(
    db: &sea_orm::DatabaseConnection,
    headers: &poem::http::HeaderMap,
    init_key: Option<&str>,
    connected_as: Option<i32>,
) -> crate::utils::errors::AppResult<bool> {
    if let Some(key) = init_key {
        return Ok(crate::services::api_keys::actor_for_key(db, key)
            .await?
            .is_some());
    }
    match crate::auth::request::resolve_actor(db, headers).await {
        Ok(Some(a)) => Ok(connected_as == Some(a.user_id)),
        Ok(None) | Err(AppError::Unauthorized) => Ok(connected_as.is_none()),
        Err(e) => Err(e),
    }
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
    use crate::auth::request::{Credential, credential};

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
    let headers = headers.clone();
    let connected_as = base.actor.as_ref().map(|a| a.user_id);
    websocket
        .protocols(async_graphql::http::ALL_WEBSOCKET_PROTOCOLS)
        .on_upgrade(move |stream| async move {
            // API key sent in `connection_init`, kept for re-validation.
            let init_key = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
            let init_key_w = init_key.clone();
            let init_db = db.clone();
            let serve = async_graphql_poem::GraphQLWebSocket::new(stream, schema, protocol)
                .on_connection_init(move |payload: serde_json::Value| async move {
                    let mut ctx = base;
                    if let Some(key) = payload.get("apiKey").and_then(|v| v.as_str()) {
                        let actor = crate::services::api_keys::actor_for_key(&init_db, key)
                            .await
                            .map_err(|_| async_graphql::Error::new("Internal server error"))?
                            .ok_or_else(|| async_graphql::Error::new("Invalid API key"))?;
                        ctx.actor = Some(actor);
                        *init_key_w.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(key.to_string());
                    }
                    let mut data = async_graphql::Data::default();
                    data.insert(ctx);
                    Ok(data)
                })
                .serve();
            // Close the socket (by dropping it) once its credential was
            // revoked or expired.
            let watch = async {
                loop {
                    tokio::time::sleep(ws::REVALIDATE_EVERY).await;
                    let key = init_key.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    match still_valid(&db, &headers, key.as_deref(), connected_as).await {
                        Ok(true) => {}
                        Ok(false) => {
                            tracing::info!("closing GraphQL WebSocket: credential revoked");
                            return;
                        }
                        Err(e) => tracing::warn!(error = %e, "WebSocket re-validation failed"),
                    }
                }
            };
            tokio::select! {
                _ = serve => {}
                _ = watch => {}
            }
        })
        .into_response()
}

#[cfg(test)]
mod ws_tests {
    use super::*;
    use crate::auth::sessions::{self, ClientInfo, SESSION_COOKIE};
    use crate::database::entities::login;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set, EntityTrait};

    /// A socket opened with a session stops validating once the session is
    /// revoked. Needs `MAILER_TEST_DATABASE_URL`; skipped otherwise.
    #[tokio::test]
    async fn db_socket_credentials_are_revalidated() {
        let Some(db) = crate::database::test_db().await else {
            return;
        };
        let user = login::ActiveModel {
            username: Set(Some(format!(
                "ws-{}@example.com",
                chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
            ))),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let token = sessions::create(
            &db,
            user.id,
            &ClientInfo {
                ip: None,
                user_agent: None,
            },
        )
        .await
        .unwrap();
        let mut headers = poem::http::HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("{SESSION_COOKIE}={token}").parse().unwrap(),
        );
        assert!(
            still_valid(&db, &headers, None, Some(user.id))
                .await
                .unwrap()
        );
        // Someone else's socket can't ride on it, an anonymous one stays valid.
        assert!(
            !still_valid(&db, &headers, None, Some(user.id + 1))
                .await
                .unwrap()
        );
        assert!(
            still_valid(&db, &poem::http::HeaderMap::new(), None, None)
                .await
                .unwrap()
        );
        sessions::revoke_token(&db, &token).await.unwrap();
        assert!(
            !still_valid(&db, &headers, None, Some(user.id))
                .await
                .unwrap()
        );
        // A revoked/unknown connection_init key.
        assert!(
            !still_valid(&db, &headers, Some("mlr_nope"), Some(user.id))
                .await
                .unwrap()
        );
        login::Entity::delete_by_id(user.id)
            .exec(&db)
            .await
            .unwrap();
    }
}
