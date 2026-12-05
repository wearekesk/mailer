pub mod files;
pub mod subscription;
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
            get(tracking::link_click),
        )
        .at(
            "/o/:campaign_token/:subscriber_token",
            get(tracking::open_pixel),
        )
        .at(
            "/w/:campaign_token/:subscriber_token",
            get(tracking::web_version),
        )
        // ── Subscription (public) ────────────────────────────────────────────
        .at(
            "/subscribe/:list_token",
            get(subscription::subscribe_form).post(subscription::subscribe),
        )
        .at(
            "/unsubscribe/success",
            get(subscription::unsubscribe_success),
        )
        .at(
            "/unsubscribe/:list_token/:subscriber_token",
            get(subscription::unsubscribe_form).post(subscription::unsubscribe),
        )
        .at("/confirm", get(subscription::confirm))
        .at("/reconsent/success", get(subscription::reconsent_success))
        .at("/delete/:list_token", post(subscription::delete_from_list))
        .at(
            "/subscription/:list_token/:subscriber_token",
            get(subscription::subscription_page).post(subscription::subscription_save),
        )
        // ── Webhooks ─────────────────────────────────────────────────────────
        .at("/webhooks/sns/bounce", post(webhooks::sns_bounce))
        .at("/webhooks/sns/complaint", post(webhooks::sns_complaint))
        .at("/webhooks/sns/confirm", post(webhooks::sns_confirm))
        .at("/webhooks/elasticemail", post(webhooks::elasticemail))
        .at("/webhooks/mailjet", post(webhooks::mailjet))
        .at("/webhooks/sendgrid", post(webhooks::sendgrid))
        // ── GraphQL ──────────────────────────────────────────────────────────
        .at(
            "/graphql",
            get(crate::graphql::graphiql).post(crate::graphql::graphql_handler),
        )
        .at("/healthz", get(healthz))
        // ── Model Context Protocol (MCP for AI Agents) ────────────────────────
        .nest("/v1/mcp", crate::mcp::mcp_endpoint(state.clone()))
        .nest("/uploads", StaticFilesEndpoint::new("./uploads"))
        // ── Authenticated downloads (CSV exports, previews) ──────────────────
        .nest("/files", files::routes())
        // Attach shared state so every handler can extract Data<&AppState>
        .data(crate::graphql::build_schema(Some(state.clone())))
        .data(state)
        // CookieJar extractor (used by the session/auth modules) panics at
        // runtime without this middleware — see poem's request.rs:432.
        .with(CookieJarManager::new())
        // Convert any handler panic into a 500 response instead of dropping
        // the connection, so a single bad page doesn't take down the server.
        .with(CatchPanic::new())
}

#[poem::handler]
fn healthz() -> &'static str {
    "ok"
}
