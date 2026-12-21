//! Audience CSV exports: list subscribers, segment members, skipped import
//! rows, form submissions.

use poem::{
    Request, Response, handler,
    web::{Data, Path},
};

use super::{csv_response, error_response, require_actor};
use crate::AppState;
use crate::services::{forms, segments, subscribers};
use crate::utils::errors::AppError;
use crate::utils::opaque_id::{Form, ImportJob, List, OpaqueId, Segment};

fn parse<T: crate::utils::opaque_id::OpaqueTag>(raw: &str, what: &str) -> Result<i32, Response> {
    raw.parse::<OpaqueId<T>>()
        .map(|id| id.raw())
        .map_err(|_| error_response(&AppError::not_found(what)))
}

fn slug(name: Option<&str>, fallback: &str) -> String {
    let s: String = name
        .unwrap_or("")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

/// `GET /files/lists/:list_id/subscribers.csv`
#[handler]
pub async fn list_subscribers_csv(
    req: &Request,
    Path(list_id): Path<String>,
    Data(state): Data<&AppState>,
) -> Response {
    let actor = match require_actor(state, req).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let id = match parse::<List>(&list_id, "list") {
        Ok(id) => id,
        Err(r) => return r,
    };
    match subscribers::export_csv(&state.db, &actor, id).await {
        Ok((list, body)) => csv_response(
            &format!("{}-subscribers.csv", slug(list.name.as_deref(), "list")),
            body,
        ),
        Err(e) => error_response(&e),
    }
}

/// `GET /files/segments/:segment_id/members.csv`
#[handler]
pub async fn segment_members_csv(
    req: &Request,
    Path(segment_id): Path<String>,
    Data(state): Data<&AppState>,
) -> Response {
    let actor = match require_actor(state, req).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let id = match parse::<Segment>(&segment_id, "segment") {
        Ok(id) => id,
        Err(r) => return r,
    };
    match segments::export_members_csv(&state.db, &actor, id).await {
        Ok((seg, body)) => csv_response(
            &format!("{}-members.csv", slug(seg.name.as_deref(), "segment")),
            body,
        ),
        Err(e) => error_response(&e),
    }
}

/// `GET /files/forms/:form_id/submissions.csv`
#[handler]
pub async fn form_submissions_csv(
    req: &Request,
    Path(form_id): Path<String>,
    Data(state): Data<&AppState>,
) -> Response {
    let actor = match require_actor(state, req).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let id = match parse::<Form>(&form_id, "form") {
        Ok(id) => id,
        Err(r) => return r,
    };
    match forms::export_csv(&state.db, &actor, id).await {
        Ok((form, body)) => csv_response(
            &format!("{}-submissions.csv", slug(Some(&form.name), "form")),
            body,
        ),
        Err(e) => error_response(&e),
    }
}

/// `GET /files/imports/:job_id/skipped.csv`
#[handler]
pub async fn import_skipped_csv(
    req: &Request,
    Path(job_id): Path<String>,
    Data(state): Data<&AppState>,
) -> Response {
    let actor = match require_actor(state, req).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let id = match parse::<ImportJob>(&job_id, "import job") {
        Ok(id) => id,
        Err(r) => return r,
    };
    match subscribers::skipped_csv(&state.db, &actor, id).await {
        Ok(body) => csv_response("skipped-rows.csv", body),
        Err(e) => error_response(&e),
    }
}
