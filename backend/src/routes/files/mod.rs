//! Authenticated file downloads (`GET /files/...`): CSV exports and HTML
//! previews. Bodies that don't fit GraphQL are served here; every handler
//! resolves the caller with [`crate::auth::request::resolve_actor`] and goes
//! through the authorized service layer.

pub mod platform;

use poem::{
    IntoResponse, Response, Route,
    http::{StatusCode, header},
};

use crate::utils::errors::AppError;

pub fn routes() -> Route {
    Route::new().nest("/", platform::routes())
}

/// `200 text/csv` attachment.
pub fn csv_response(filename: &str, body: Vec<u8>) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .header(header::CACHE_CONTROL, "private, no-store")
        .header("x-content-type-options", "nosniff")
        .body(body)
}

/// Map a service error onto an HTTP status with a plain-text body.
pub fn error_response(e: &AppError) -> Response {
    let status = match e {
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::Unauthorized => StatusCode::UNAUTHORIZED,
        AppError::Forbidden => StatusCode::FORBIDDEN,
        AppError::BadRequest(_) | AppError::Validation { .. } => StatusCode::BAD_REQUEST,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        AppError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        AppError::Database(_) | AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, e.public_message()).into_response()
}
