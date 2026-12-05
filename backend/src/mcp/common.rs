//! Helpers shared by MCP tool modules.

use rmcp::{ErrorData, handler::server::tool::Extension, schemars::JsonSchema};
use serde::{Deserialize, Serialize};

use crate::auth::Actor;
use crate::utils::errors::AppError;

/// The authenticated caller, injected by [`super::ApiKeyAuth`].
pub fn actor(parts: &Extension<http::request::Parts>) -> Result<Actor, ErrorData> {
    parts
        .0
        .extensions
        .get::<Actor>()
        .cloned()
        .ok_or_else(|| ErrorData::invalid_request("Unauthenticated", None))
}

/// Map a service error onto an MCP error, keeping the stable code in `data`.
pub fn err(e: AppError) -> ErrorData {
    let data = Some(serde_json::json!({ "code": e.code() }));
    let msg = e.public_message();
    match e {
        AppError::NotFound(_) => ErrorData::resource_not_found(msg, data),
        AppError::BadRequest(_) | AppError::Validation { .. } | AppError::Conflict(_) => {
            ErrorData::invalid_params(msg, data)
        }
        AppError::Unauthorized | AppError::Forbidden | AppError::RateLimited => {
            ErrorData::invalid_request(msg, data)
        }
        AppError::Database(_) | AppError::Internal(_) => ErrorData::internal_error(msg, data),
    }
}

#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
pub struct EmptyParams {}

/// Generic acknowledgement.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Ack {
    pub ok: bool,
}

impl Ack {
    pub fn ok() -> Self {
        Self { ok: true }
    }
}
