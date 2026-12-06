//! Email tracking endpoints for click tracking, open tracking, and web preview.
//!
//! - `GET /t/:link/:subscriber/:campaign` — link click + redirect
//! - `GET /o/:campaign/:subscriber`        — open tracking pixel
//! - `GET /w/:campaign/:subscriber`        — "view in browser" page
//!
//! Identifiers are [`OpaqueId`](crate::utils::opaque_id::OpaqueId) tokens so
//! a leaked URL cannot be reverse-engineered to internal row ids.

use poem::{
    Request, Response, handler,
    http::{Method, StatusCode, header},
    web::{Data, Path},
};

use crate::AppState;
use crate::services::user_agent::RequestInfo;
use crate::services::{campaigns, tracking};
use crate::utils::opaque_id::{AresEmail, Campaign, Link, OpaqueId, Subscriber};

/// 1×1 transparent GIF returned for open-pixel requests.
static PIXEL_GIF: &[u8] = &[
    0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0xff, 0xff, 0xff,
    0x00, 0x00, 0x00, 0x21, 0xf9, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x44, 0x01, 0x00, 0x3b,
];

/// User-Agent, client IP and method of a tracking request (for the
/// device/client breakdown and bot/MPP rules).
fn request_info(req: &Request) -> RequestInfo {
    RequestInfo {
        user_agent: req
            .headers()
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.chars().take(512).collect()),
        ip: crate::utils::client_ip::client_ip(req),
        is_head: req.method() == Method::HEAD,
    }
}

/// `GET|HEAD /t/:link/:subscriber/:campaign` — record a click and redirect.
#[handler]
pub async fn link_click(
    req: &Request,
    Path((link_token, subscriber_token, campaign_token)): Path<(
        OpaqueId<Link>,
        OpaqueId<Subscriber>,
        OpaqueId<Campaign>,
    )>,
    Data(state): Data<&AppState>,
) -> Response {
    match tracking::record_click(
        &state.db,
        link_token.raw(),
        subscriber_token.raw(),
        campaign_token.raw(),
        &request_info(req),
    )
    .await
    {
        Ok(result) => {
            // Links stored before entity decoding moved to send time may
            // still hold `&amp;`.
            let mut url = html_escape::decode_html_entities(&result.redirect_to).into_owned();
            if !url.to_lowercase().starts_with("http") {
                url = format!("http://{url}");
            }
            Response::builder()
                .status(StatusCode::MOVED_PERMANENTLY)
                .header("Location", url)
                .header("X-Robots-Tag", "none")
                .body(())
        }
        Err(e) => {
            tracing::warn!(error = ?e, link = ?link_token, "link_click failed");
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("Content-Type", "text/html; charset=utf-8")
                .body("<h2>Link no longer exists</h2>")
        }
    }
}

/// `GET|HEAD /o/:campaign/:subscriber` — return the 1×1 GIF and record an open.
/// (Autoresponder emails sent before `/o/ar/…` existed carry campaign 0.)
#[handler]
pub async fn open_pixel(
    req: &Request,
    Path((campaign_token, subscriber_token)): Path<(OpaqueId<Campaign>, OpaqueId<Subscriber>)>,
    Data(state): Data<&AppState>,
) -> Response {
    pixel(
        state,
        req,
        campaign_token.raw(),
        None,
        subscriber_token.raw(),
    )
    .await
}

/// `GET|HEAD /o/ar/:ares_email/:subscriber` — open pixel of an autoresponder
/// email; the open is recorded against the autoresponder email.
#[handler]
pub async fn ares_open_pixel(
    req: &Request,
    Path((ares_token, subscriber_token)): Path<(OpaqueId<AresEmail>, OpaqueId<Subscriber>)>,
    Data(state): Data<&AppState>,
) -> Response {
    pixel(
        state,
        req,
        0,
        Some(ares_token.raw()),
        subscriber_token.raw(),
    )
    .await
}

async fn pixel(
    state: &AppState,
    req: &Request,
    campaign_id: i32,
    ares_email_id: Option<i32>,
    subscriber_id: i32,
) -> Response {
    if let Err(e) = tracking::record_open(
        &state.db,
        campaign_id,
        ares_email_id,
        subscriber_id,
        &request_info(req),
    )
    .await
    {
        tracing::warn!(error = ?e, "record_open failed");
    }

    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "image/gif")
        .header("Cache-Control", "no-store, no-cache, must-revalidate")
        .header("Pragma", "no-cache")
        .header("X-Robots-Tag", "none")
        .body(PIXEL_GIF.to_vec())
}

/// `GET /w/:campaign/:subscriber` — "view in browser" web version of a
/// campaign, personalised for the subscriber. Served with a sandbox CSP so
/// campaign HTML cannot run scripts on the app origin.
#[handler]
pub async fn web_version(
    Path((campaign_token, subscriber_token)): Path<(OpaqueId<Campaign>, OpaqueId<Subscriber>)>,
    Data(state): Data<&AppState>,
) -> Response {
    let (campaign, subscriber) = (campaign_token.raw(), subscriber_token.raw());
    let app_url = &state.config.app_url;
    web_page(if campaign == 0 && subscriber > 0 {
        // Autoresponder emails sent before `/w/ar/…` carried campaign 0.
        crate::services::autoresponders::legacy_web_version(&state.db, app_url, subscriber).await
    } else {
        campaigns::web_version(&state.db, app_url, campaign, subscriber).await
    })
}

/// `GET /w/ar/:ares_email/:subscriber` — browser version of an autoresponder
/// email. (Emails sent before this route carry `/w/<campaign 0>/…`.)
#[handler]
pub async fn ares_web_version(
    Path((ares_token, subscriber_token)): Path<(OpaqueId<AresEmail>, OpaqueId<Subscriber>)>,
    Data(state): Data<&AppState>,
) -> Response {
    web_page(
        crate::services::autoresponders::web_version(
            &state.db,
            &state.config.app_url,
            ares_token.raw(),
            subscriber_token.raw(),
        )
        .await,
    )
}

/// The sandboxed HTML response shared by both web versions.
fn web_page(result: crate::utils::errors::AppResult<String>) -> Response {
    match result {
        Ok(body) => Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "text/html; charset=utf-8")
            .header(
                "Content-Security-Policy",
                crate::routes::files::sending::SANDBOX_CSP,
            )
            .header("X-Content-Type-Options", "nosniff")
            .header("X-Robots-Tag", "none")
            .body(body),
        Err(e) => {
            if !matches!(e, crate::utils::errors::AppError::NotFound(_)) {
                tracing::warn!(error = %e, "web version failed");
            }
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header("Content-Type", "text/html; charset=utf-8")
                .body("<h2>Email not found</h2>")
        }
    }
}
