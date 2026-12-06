//! Per-request data available to resolvers.

use async_graphql::Context;
use sea_orm::DatabaseConnection;

use crate::AppState;
use crate::auth::Actor;
use crate::auth::sessions::ClientInfo;
use crate::utils::errors::{AppError, AppResult};

/// Request-scoped context inserted by the HTTP handler.
#[derive(Clone)]
pub struct RequestCtx {
    pub actor: Option<Actor>,
    pub client: ClientInfo,
    /// Raw session token from the cookie, if any (for logout).
    pub session_token: Option<String>,
    /// Pending-2FA cookie value, if any.
    pub pre_2fa_token: Option<String>,
    /// Whether cookies should carry the `Secure` flag.
    pub secure_cookies: bool,
}

pub fn state<'a>(ctx: &Context<'a>) -> &'a AppState {
    ctx.data_unchecked::<AppState>()
}

pub fn db<'a>(ctx: &Context<'a>) -> &'a DatabaseConnection {
    &state(ctx).db
}

pub fn req<'a>(ctx: &Context<'a>) -> &'a RequestCtx {
    ctx.data_unchecked::<RequestCtx>()
}

/// The authenticated caller or `UNAUTHENTICATED`.
pub fn actor<'a>(ctx: &Context<'a>) -> AppResult<&'a Actor> {
    req(ctx).actor.as_ref().ok_or(AppError::Unauthorized)
}
