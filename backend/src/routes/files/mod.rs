//! Authenticated file downloads (`GET /files/...`): CSV exports and other
//! binary/HTML bodies that don't fit GraphQL. Each request resolves the
//! [`Actor`](crate::auth::Actor) from the session cookie or API key and goes
//! through the authorized service layer. GETs are CSRF-exempt.

pub mod audience;
pub mod platform;
pub mod sending;

use poem::{IntoResponse, Request, Response, Route, get, http::StatusCode};

use crate::AppState;
use crate::auth::Actor;
use crate::auth::request::resolve_actor;
use crate::utils::errors::AppError;

pub fn routes() -> Route {
    sending::mount(Route::new())
        .at(
            "/lists/:list_id/subscribers.csv",
            get(audience::list_subscribers_csv),
        )
        .at(
            "/segments/:segment_id/members.csv",
            get(audience::segment_members_csv),
        )
        .at(
            "/imports/:job_id/skipped.csv",
            get(audience::import_skipped_csv),
        )
        .at(
            "/forms/:form_id/submissions.csv",
            get(audience::form_submissions_csv),
        )
        .at(
            "/brands/:id/suppression.csv",
            get(platform::suppression_csv),
        )
        .at(
            "/brands/:id/blocked-domains.csv",
            get(platform::blocked_domains_csv),
        )
}

/// The caller, or an error response for anonymous / invalid credentials.
pub async fn require_actor(state: &AppState, req: &Request) -> Result<Actor, Response> {
    match resolve_actor(&state.db, req.headers()).await {
        Ok(Some(a)) => Ok(a),
        Ok(None) | Err(AppError::Unauthorized) => Err(error_response(&AppError::Unauthorized)),
        Err(e) => Err(error_response(&e)),
    }
}

/// Map a service error to an HTTP status with a plain-text body.
pub fn error_response(e: &AppError) -> Response {
    let status = match e {
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::Unauthorized => StatusCode::UNAUTHORIZED,
        AppError::Forbidden | AppError::Denied(_) => StatusCode::FORBIDDEN,
        AppError::Validation { .. } | AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        AppError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        AppError::Database(_) | AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, e.public_message()).into_response()
}

/// `text/csv` attachment.
pub fn csv_response(filename: &str, body: Vec<u8>) -> Response {
    let safe: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "text/csv; charset=utf-8")
        .header(
            "Content-Disposition",
            format!("attachment; filename=\"{safe}\""),
        )
        .header("Cache-Control", "no-store")
        .body(body)
}
