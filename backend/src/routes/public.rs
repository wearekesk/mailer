//! The two public endpoints that can't be GraphQL:
//!
//! - `POST /unsubscribe/:list/:subscriber`: RFC 8058 one-click
//!   unsubscribe (`List-Unsubscribe-Post: List-Unsubscribe=One-Click`), sent
//!   by mail clients without any page interaction.
//! - `POST /forms/subscribe/:list`: target of the copy-paste HTML embed form
//!   (`services::embed`); redirects to the list's redirect URL or back to the
//!   hosted subscribe page with `?status=<outcome>`.

use std::collections::HashMap;

use poem::{
    Request, Response, handler,
    http::StatusCode,
    web::{Data, Form, Path},
};

use crate::AppState;
use crate::services::public::{self, SubscribeInput};
use crate::services::rate_limit::{self, Bucket};
use crate::services::subscribers::SubscribeOutcome;
use crate::utils::opaque_id::{List, OpaqueId, Subscriber};

fn ip_key(req: &Request) -> String {
    crate::utils::client_ip::client_ip(req).unwrap_or_else(|| "-".into())
}

/// `POST /unsubscribe/:list_token/:subscriber_token`
#[handler]
pub async fn one_click_unsubscribe(
    Path((list, sub)): Path<(String, String)>,
    Data(state): Data<&AppState>,
) -> StatusCode {
    // Keyed on the (unguessable) subscriber token, not the ip: mailbox
    // providers send these from shared infrastructure, and behind an
    // untrusted proxy every request has the same ip.
    if rate_limit::check(Bucket::Public, &format!("unsub|{sub}")).is_err() {
        return StatusCode::TOO_MANY_REQUESTS;
    }
    let (Ok(list), Ok(sub)) = (
        list.parse::<OpaqueId<List>>(),
        sub.parse::<OpaqueId<Subscriber>>(),
    ) else {
        return StatusCode::NOT_FOUND;
    };
    let base = public::public_base(&state.config);
    match public::unsubscribe(&state.db, &base, list.raw(), sub.raw()).await {
        Ok(r) if r.ok => StatusCode::OK,
        Ok(_) => StatusCode::NOT_FOUND,
        Err(e) => {
            tracing::error!(error = %e, "one-click unsubscribe failed");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn outcome_slug(o: SubscribeOutcome) -> &'static str {
    match o {
        SubscribeOutcome::Subscribed => "subscribed",
        SubscribeOutcome::AlreadySubscribed => "already_subscribed",
        SubscribeOutcome::ConfirmationSent => "confirmation_sent",
        SubscribeOutcome::Suppressed => "suppressed",
        SubscribeOutcome::Bounced => "bounced",
        SubscribeOutcome::InvalidList => "invalid_list",
        SubscribeOutcome::Unsubscribed => "unsubscribed",
    }
}

fn redirect(to: &str) -> Response {
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header("Location", to)
        .finish()
}

/// `POST /forms/subscribe/:list_token` (form-encoded).
#[handler]
pub async fn form_subscribe(
    req: &Request,
    Path(list): Path<String>,
    Form(form): Form<HashMap<String, String>>,
    Data(state): Data<&AppState>,
) -> Response {
    let base = public::public_base(&state.config);
    let token: String = url::form_urlencoded::byte_serialize(list.as_bytes()).collect();
    let back = |status: &str| redirect(&format!("{base}/subscribe/{token}?status={status}"));
    if rate_limit::check(Bucket::Public, &ip_key(req)).is_err() {
        return back("rate_limited");
    }
    let Ok(list_id) = list.parse::<OpaqueId<List>>() else {
        return back("invalid_list");
    };
    let get = |k: &str| form.get(k).cloned();
    const RESERVED: &[&str] = &[
        "email",
        "name",
        "gdpr",
        "website",
        "g-recaptcha-response",
        "cf-turnstile-response",
        "referrer",
        "submit",
    ];
    let custom_fields = form
        .iter()
        .filter(|(k, _)| !RESERVED.contains(&k.to_ascii_lowercase().as_str()))
        .map(|(k, v)| (k.clone(), Some(v.clone())))
        .collect();
    let input = SubscribeInput {
        list_id: list_id.raw(),
        email: get("email").unwrap_or_default(),
        name: get("name"),
        custom_fields,
        gdpr_consent: matches!(
            get("gdpr")
                .as_deref()
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("true" | "on" | "1" | "yes")
        ),
        captcha_token: get("cf-turnstile-response").or_else(|| get("g-recaptcha-response")),
        website: get(crate::services::embed::HONEYPOT_FIELD),
        referrer: get("referrer").or_else(|| {
            req.headers()
                .get("referer")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        }),
        ip: crate::utils::client_ip::client_ip(req),
    };
    match public::subscribe(&state.db, &base, input).await {
        Ok(r) => match r.redirect_url {
            Some(url) => redirect(&url),
            None => back(outcome_slug(r.outcome)),
        },
        Err(crate::utils::errors::AppError::Validation { .. }) => back("invalid"),
        Err(e) => {
            tracing::error!(error = %e, "form subscribe failed");
            back("error")
        }
    }
}

/// `POST /forms/delete/:list_token` (and the legacy `/delete/:list_token`),
/// form-encoded `email`. Never deletes directly: it emails a confirmation
/// link, then shows the same "check your inbox" page for every address.
#[handler]
pub async fn form_request_deletion(
    req: &Request,
    Path(list): Path<String>,
    Form(form): Form<HashMap<String, String>>,
    Data(state): Data<&AppState>,
) -> Response {
    let base = public::public_base(&state.config);
    let token: String = url::form_urlencoded::byte_serialize(list.as_bytes()).collect();
    let back = |status: &str| redirect(&format!("{base}/delete-data/{token}?status={status}"));
    if rate_limit::check(Bucket::Public, &ip_key(req)).is_err() {
        return back("rate_limited");
    }
    let Ok(list_id) = list.parse::<OpaqueId<List>>() else {
        return back("invalid_list");
    };
    let email = form.get("email").map(String::as_str).unwrap_or_default();
    if let Err(e) = public::request_data_deletion(&state.db, &base, list_id.raw(), email).await {
        tracing::warn!(error = %e, "form data-deletion request failed");
    }
    back("sent")
}
