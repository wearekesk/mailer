use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] sea_orm::DbErr),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Bad request: {0}")]
    BadRequest(String),

    /// Field-level validation failure (surfaced to forms).
    #[error("{message}")]
    Validation { field: String, message: String },

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Unauthorized")]
    Unauthorized,

    /// Authenticated but not allowed (sub-user restriction, main-user-only
    /// action). Ownership failures use `NotFound` so ids can't be probed.
    #[error("Forbidden")]
    Forbidden,

    /// FORBIDDEN with a reason the caller can act on (for example, an
    /// operation that only API keys may call).
    #[error("{0}")]
    Denied(String),

    #[error("Too many requests")]
    RateLimited,

    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            field: field.into(),
            message: message.into(),
        }
    }

    pub fn not_found(what: impl Into<String>) -> Self {
        Self::NotFound(what.into())
    }

    /// Stable machine-readable code exposed to API clients
    /// (GraphQL `extensions.code`, MCP error data).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) | Self::Internal(_) => "INTERNAL",
            Self::NotFound(_) => "NOT_FOUND",
            Self::BadRequest(_) => "BAD_REQUEST",
            Self::Validation { .. } => "VALIDATION",
            Self::Conflict(_) => "CONFLICT",
            Self::Unauthorized => "UNAUTHENTICATED",
            Self::Forbidden | Self::Denied(_) => "FORBIDDEN",
            Self::RateLimited => "RATE_LIMITED",
        }
    }

    /// Message safe to show to clients: internal details are logged, not
    /// leaked.
    pub fn public_message(&self) -> String {
        match self {
            Self::Database(e) => {
                tracing::error!(error = %e, "database error");
                "Internal server error".into()
            }
            Self::Internal(e) => {
                tracing::error!(error = %e, "internal error");
                "Internal server error".into()
            }
            // Never echo raw row ids back ("campaign 42" → "campaign").
            Self::NotFound(what) => {
                let kind = what
                    .trim_end_matches(|c: char| c.is_ascii_digit() || c == '-')
                    .trim_end();
                if kind.is_empty() {
                    "Not found".into()
                } else {
                    format!("Not found: {kind}")
                }
            }
            other => other.to_string(),
        }
    }
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        Self::Internal(format!("{e:#}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::Internal(e.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_found_hides_ids() {
        assert_eq!(
            AppError::not_found("campaign 42").public_message(),
            "Not found: campaign"
        );
        assert_eq!(
            AppError::not_found("brand").public_message(),
            "Not found: brand"
        );
        assert_eq!(AppError::not_found("7").public_message(), "Not found");
    }
}
