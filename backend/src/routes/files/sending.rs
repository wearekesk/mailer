//! Campaign / template / autoresponder files:
//!
//! - `GET /files/campaigns/:id/preview[?view=plain][&chrome=1]`
//! - `GET /files/campaigns/:id/report.csv`
//! - `GET /files/campaigns/:id/attachments/:filename`
//! - `GET /files/templates/:id/preview`
//! - `GET /files/autoresponder-emails/:id/preview`
//! - `GET /files/autoresponder-emails/:id/report.csv`
//! - `GET /files/autoresponder-emails/:id/attachments/:filename`
//! - `GET /files/brands/:id/campaigns.csv`
//!
//! The caller is resolved from the session cookie or API key; ids are
//! opaque tokens and foreign ids yield 404. User-authored HTML is served
//! with a `sandbox` CSP that blocks scripts and forms, so it can't act on
//! the app origin (the files are proxied through the frontend's origin).

use std::path::Path;

use poem::{
    Request, Response, Route, get, handler,
    http::{StatusCode, header},
    web::{Data, Path as PathParam, Query},
};
use serde::Deserialize;

use crate::AppState;
use crate::auth::Actor;
use crate::auth::request::resolve_actor;
use crate::services::preview::{PreviewMode, PreviewTarget, render_for};
use crate::services::reports::{self, ReportSource};
use crate::services::{autoresponders, campaigns};
use crate::utils::errors::{AppError, AppResult};
use crate::utils::opaque_id::{AresEmail, Brand, Campaign, OpaqueId, Template};

/// CSP for user-authored HTML: scripts, forms and plugins are blocked.
pub const SANDBOX_CSP: &str = "sandbox allow-same-origin allow-popups allow-popups-to-escape-sandbox; script-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";

pub fn mount(route: Route) -> Route {
    route
        .at("/campaigns/:id/preview", get(campaign_preview))
        .at("/campaigns/:id/report.csv", get(campaign_report_csv))
        .at(
            "/campaigns/:id/attachments/:filename",
            get(campaign_attachment),
        )
        .at("/templates/:id/preview", get(template_preview))
        .at("/autoresponder-emails/:id/preview", get(ares_preview))
        .at("/autoresponder-emails/:id/report.csv", get(ares_report_csv))
        .at(
            "/autoresponder-emails/:id/attachments/:filename",
            get(ares_attachment),
        )
        .at("/brands/:id/campaigns.csv", get(brand_campaigns_csv))
}

#[derive(Debug, Deserialize, Default)]
pub struct PreviewQuery {
    pub view: Option<String>,
    pub chrome: Option<String>,
}

fn status_for(e: &AppError) -> StatusCode {
    match e {
        AppError::NotFound(_) => StatusCode::NOT_FOUND,
        AppError::Unauthorized => StatusCode::UNAUTHORIZED,
        AppError::Forbidden | AppError::Denied(_) => StatusCode::FORBIDDEN,
        AppError::Validation { .. } | AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        AppError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        AppError::Database(_) | AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn error(e: AppError) -> Response {
    Response::builder()
        .status(status_for(&e))
        .content_type("text/plain; charset=utf-8")
        .header("X-Content-Type-Options", "nosniff")
        .body(e.public_message())
}

async fn caller(state: &AppState, req: &Request) -> AppResult<Actor> {
    resolve_actor(&state.db, req.headers())
        .await?
        .ok_or(AppError::Unauthorized)
}

fn html(body: String) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .content_type("text/html; charset=utf-8")
        .header(header::CACHE_CONTROL, "private, no-store")
        .header("Content-Security-Policy", SANDBOX_CSP)
        .header("X-Content-Type-Options", "nosniff")
        .header("X-Frame-Options", "SAMEORIGIN")
        .header("X-Robots-Tag", "none")
        .body(body)
}

fn download(bytes: Vec<u8>, content_type: &str, filename: &str) -> Response {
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
        .content_type(content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{safe}\""),
        )
        .header(header::CACHE_CONTROL, "private, no-store")
        .header("Content-Security-Policy", SANDBOX_CSP)
        .header("X-Content-Type-Options", "nosniff")
        .body(bytes)
}

fn respond(r: AppResult<Response>) -> Response {
    r.unwrap_or_else(error)
}

async fn preview(
    state: &AppState,
    req: &Request,
    target: PreviewTarget,
    q: &PreviewQuery,
) -> AppResult<Response> {
    let actor = caller(state, req).await?;
    let chrome = matches!(q.chrome.as_deref(), Some("1" | "true"));
    let body = render_for(
        &state.db,
        &actor,
        &state.config.app_url,
        target,
        PreviewMode::from_query(q.view.as_deref()),
        chrome,
    )
    .await?;
    Ok(html(body))
}

#[handler]
pub async fn campaign_preview(
    req: &Request,
    PathParam(id): PathParam<OpaqueId<Campaign>>,
    Query(q): Query<PreviewQuery>,
    Data(state): Data<&AppState>,
) -> Response {
    respond(preview(state, req, PreviewTarget::Campaign(id.raw()), &q).await)
}

#[handler]
pub async fn template_preview(
    req: &Request,
    PathParam(id): PathParam<OpaqueId<Template>>,
    Query(q): Query<PreviewQuery>,
    Data(state): Data<&AppState>,
) -> Response {
    respond(preview(state, req, PreviewTarget::Template(id.raw()), &q).await)
}

#[handler]
pub async fn ares_preview(
    req: &Request,
    PathParam(id): PathParam<OpaqueId<AresEmail>>,
    Query(q): Query<PreviewQuery>,
    Data(state): Data<&AppState>,
) -> Response {
    respond(preview(state, req, PreviewTarget::AresEmail(id.raw()), &q).await)
}

async fn report_csv(
    state: &AppState,
    req: &Request,
    source: ReportSource,
    name: String,
) -> AppResult<Response> {
    let actor = caller(state, req).await?;
    let bytes = reports::csv(&state.db, &actor, source).await?;
    Ok(download(bytes, "text/csv; charset=utf-8", &name))
}

#[handler]
pub async fn campaign_report_csv(
    req: &Request,
    PathParam(id): PathParam<OpaqueId<Campaign>>,
    Data(state): Data<&AppState>,
) -> Response {
    respond(
        report_csv(
            state,
            req,
            ReportSource::Campaign(id.raw()),
            format!("campaign-{id}-report.csv"),
        )
        .await,
    )
}

#[handler]
pub async fn ares_report_csv(
    req: &Request,
    PathParam(id): PathParam<OpaqueId<AresEmail>>,
    Data(state): Data<&AppState>,
) -> Response {
    respond(
        report_csv(
            state,
            req,
            ReportSource::AresEmail(id.raw()),
            format!("autoresponder-email-{id}-report.csv"),
        )
        .await,
    )
}

#[handler]
pub async fn brand_campaigns_csv(
    req: &Request,
    PathParam(id): PathParam<OpaqueId<Brand>>,
    Data(state): Data<&AppState>,
) -> Response {
    let r = async {
        let actor = caller(state, req).await?;
        let bytes = campaigns::export_brand_csv(&state.db, &actor, id.raw()).await?;
        Ok(download(
            bytes,
            "text/csv; charset=utf-8",
            &format!("brand-{id}-campaigns.csv"),
        ))
    };
    respond(r.await)
}

#[handler]
pub async fn campaign_attachment(
    req: &Request,
    PathParam((id, filename)): PathParam<(OpaqueId<Campaign>, String)>,
    Data(state): Data<&AppState>,
) -> Response {
    let r = async {
        let actor = caller(state, req).await?;
        let (bytes, ct) = campaigns::read_attachment(
            &state.db,
            &actor,
            Path::new(&state.config.uploads_dir),
            id.raw(),
            &filename,
        )
        .await?;
        Ok(download(bytes, &ct, &filename))
    };
    respond(r.await)
}

#[handler]
pub async fn ares_attachment(
    req: &Request,
    PathParam((id, filename)): PathParam<(OpaqueId<AresEmail>, String)>,
    Data(state): Data<&AppState>,
) -> Response {
    let r = async {
        let actor = caller(state, req).await?;
        let (bytes, ct) = autoresponders::read_attachment(
            &state.db,
            &actor,
            Path::new(&state.config.uploads_dir),
            id.raw(),
            &filename,
        )
        .await?;
        Ok(download(bytes, &ct, &filename))
    };
    respond(r.await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_statuses() {
        assert_eq!(status_for(&AppError::not_found("x")), StatusCode::NOT_FOUND);
        assert_eq!(
            status_for(&AppError::Unauthorized),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(status_for(&AppError::Forbidden), StatusCode::FORBIDDEN);
    }

    #[test]
    fn download_sanitizes_filename() {
        let r = download(vec![], "text/csv", "a\"b\r\n.csv");
        let cd = r
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(cd, "attachment; filename=\"a_b__.csv\"");
    }
}
