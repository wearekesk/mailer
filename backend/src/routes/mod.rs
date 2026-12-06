pub mod body_limit;
pub mod files;
pub mod public;
pub mod tracking;
pub mod webhooks;

use poem::{
    EndpointExt, Route,
    endpoint::StaticFilesEndpoint,
    get,
    middleware::{CatchPanic, CookieJarManager},
    post,
};

use crate::AppState;

/// Assemble the full application router and attach shared state.
pub fn build(state: AppState) -> impl poem::Endpoint {
    Route::new()
        // ── Tracking ────────────────────────────────────────────────────────
        .at(
            "/t/:link_token/:subscriber_token/:campaign_token",
            get(tracking::link_click).head(tracking::link_click),
        )
        .at(
            "/o/:campaign_token/:subscriber_token",
            get(tracking::open_pixel).head(tracking::open_pixel),
        )
        .at(
            "/o/ar/:ares_email_token/:subscriber_token",
            get(tracking::ares_open_pixel).head(tracking::ares_open_pixel),
        )
        .at(
            "/w/:campaign_token/:subscriber_token",
            get(tracking::web_version),
        )
        .at(
            "/w/ar/:ares_email_token/:subscriber_token",
            get(tracking::ares_web_version),
        )
        // ── Public (non-GraphQL) ─────────────────────────────────────────────
        .at(
            "/unsubscribe/:list_token/:subscriber_token",
            post(public::one_click_unsubscribe),
        )
        .at("/forms/subscribe/:list_token", post(public::form_subscribe))
        .at(
            "/forms/delete/:list_token",
            post(public::form_request_deletion),
        )
        // Legacy embed-code targets (forms already pasted on customer sites).
        // The GETs are the Next.js pages; only the form POSTs land here.
        .at("/subscribe/:list_token", post(public::form_subscribe))
        .at("/delete/:list_token", post(public::form_request_deletion))
        // ── Webhooks ─────────────────────────────────────────────────────────
        .at("/webhooks/sns/bounce", post(webhooks::sns_bounce))
        .at("/webhooks/sns/complaint", post(webhooks::sns_complaint))
        .at("/webhooks/sns/confirm", post(webhooks::sns_confirm))
        .at("/webhooks/sns/events", post(webhooks::sns_events))
        .at("/webhooks/elasticemail", post(webhooks::elasticemail))
        .at("/webhooks/mailjet", post(webhooks::mailjet))
        .at("/webhooks/sendgrid", post(webhooks::sendgrid))
        // ── GraphQL ──────────────────────────────────────────────────────────
        .at(
            "/graphql",
            get(crate::graphql::graphiql).post(crate::graphql::graphql_handler),
        )
        .at("/graphql/ws", get(crate::graphql::graphql_ws))
        .at("/healthz", get(healthz))
        // ── Authenticated file downloads ─────────────────────────────────────
        .nest("/files", files::routes())
        // ── Model Context Protocol (MCP for AI Agents) ────────────────────────
        .nest("/v1/mcp", crate::mcp::mcp_endpoint(state.clone()))
        // Only brand logos and media-library images are public; attachments
        // under UPLOADS_DIR are served authenticated via /files.
        .nest(
            "/uploads/logos",
            StaticFilesEndpoint::new(format!("{}/logos", state.config.uploads_dir)),
        )
        .nest(
            "/uploads/media",
            StaticFilesEndpoint::new(format!("{}/media", state.config.uploads_dir)),
        )
        // Attach shared state so every handler can extract Data<&AppState>
        .data(crate::graphql::build_schema(Some(state.clone())))
        .data(state)
        // CookieJar extractor (used by the session/auth modules) panics at
        // runtime without this middleware — see poem's request.rs:432.
        .with(CookieJarManager::new())
        // 413 for bodies over the per-path limit (see `body_limit`).
        .with(body_limit::BodyLimit)
        // Convert any handler panic into a 500 response instead of dropping
        // the connection, so a single bad page doesn't take down the server.
        .with(CatchPanic::new())
}

#[poem::handler]
fn healthz() -> &'static str {
    "ok"
}
