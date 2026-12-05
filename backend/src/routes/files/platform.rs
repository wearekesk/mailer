//! Deliverability CSV exports:
//! - `GET /files/brands/{id}/suppression.csv`
//! - `GET /files/brands/{id}/blocked-domains.csv`

use poem::{
    Request, Response, Route, get, handler,
    web::{Data, Path},
};

use super::{csv_response, error_response};
use crate::AppState;
use crate::auth::{Actor, request::resolve_actor};
use crate::services::deliverability;
use crate::utils::errors::{AppError, AppResult};
use crate::utils::opaque_id::{Brand, OpaqueId};

pub fn routes() -> Route {
    Route::new()
        .at("/brands/:id/suppression.csv", get(suppression_csv))
        .at("/brands/:id/blocked-domains.csv", get(blocked_domains_csv))
}

async fn caller(state: &AppState, req: &Request) -> AppResult<Actor> {
    resolve_actor(&state.db, req.headers())
        .await?
        .ok_or(AppError::Unauthorized)
}

fn brand_id(token: &str) -> AppResult<i32> {
    token
        .parse::<OpaqueId<Brand>>()
        .map(|id| id.raw())
        .map_err(|_| AppError::not_found("brand"))
}

#[handler]
async fn suppression_csv(
    req: &Request,
    Path(token): Path<String>,
    Data(state): Data<&AppState>,
) -> Response {
    let result = async {
        let actor = caller(state, req).await?;
        let id = brand_id(&token)?;
        deliverability::export_suppressions_csv(&state.db, &actor, id).await
    }
    .await;
    match result {
        Ok(body) => csv_response("suppression.csv", body),
        Err(e) => error_response(&e),
    }
}

#[handler]
async fn blocked_domains_csv(
    req: &Request,
    Path(token): Path<String>,
    Data(state): Data<&AppState>,
) -> Response {
    let result = async {
        let actor = caller(state, req).await?;
        let id = brand_id(&token)?;
        deliverability::export_blocked_domains_csv(&state.db, &actor, id).await
    }
    .await;
    match result {
        Ok(body) => csv_response("blocked-domains.csv", body),
        Err(e) => error_response(&e),
    }
}
