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
        AppError::Unauthorized
        | AppError::Forbidden
        | AppError::Denied(_)
        | AppError::RateLimited => ErrorData::invalid_request(msg, data),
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

/// Email body format: `plain` (text only, opens not tracked), `html` (HTML
/// only) or `both` (HTML plus a plain-text alternative).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FormatArg {
    Plain,
    Html,
    Both,
}

impl From<FormatArg> for crate::database::entities::email_format::EmailFormat {
    fn from(f: FormatArg) -> Self {
        match f {
            FormatArg::Plain => Self::Plain,
            FormatArg::Html => Self::Html,
            FormatArg::Both => Self::Both,
        }
    }
}

impl From<crate::database::entities::email_format::EmailFormat> for FormatArg {
    fn from(f: crate::database::entities::email_format::EmailFormat) -> Self {
        use crate::database::entities::email_format::EmailFormat as F;
        match f {
            F::Plain => Self::Plain,
            F::Html => Self::Html,
            F::Both => Self::Both,
        }
    }
}

/// Format of new content: as given, else `plain` when only a text body is
/// supplied, else `both`.
pub fn new_content_format(
    format: Option<FormatArg>,
    html: Option<&str>,
    plain: Option<&str>,
) -> crate::database::entities::email_format::EmailFormat {
    use crate::database::entities::email_format::EmailFormat;
    let filled = |s: Option<&str>| s.is_some_and(|s| !s.trim().is_empty());
    match format {
        Some(f) => f.into(),
        None if !filled(html) && filled(plain) => EmailFormat::Plain,
        None => EmailFormat::Both,
    }
}
