//! Server-side, revocable login sessions.
//!
//! The cookie carries a random 256-bit token; only its SHA-256 digest is
//! stored (`sessions.id`), so a database leak does not yield live cookies.

use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};
use sha2::{Digest, Sha256};

use crate::database::entities::{login, sessions};
use crate::utils::errors::AppResult;

/// Cookie holding the session token.
pub const SESSION_COOKIE: &str = "mailer_session";
/// Short-lived cookie holding a pending-2FA token.
pub const PRE_2FA_COOKIE: &str = "mailer_pre_2fa";
/// Session lifetime (sliding: refreshed on use).
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;
/// Pending-2FA lifetime.
pub const PRE_2FA_TTL_SECS: i64 = 5 * 60;
/// Only touch `last_seen_at` / extend expiry at most this often.
const TOUCH_INTERVAL_SECS: i64 = 300;

/// Marker stored in `user_agent` for half-authenticated (pre-2FA) sessions.
const PRE_2FA_MARKER: &str = "\u{0}pre-2fa";

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Metadata recorded with a new session.
#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

/// Short session lifetime when "remember me" is off.
pub const SHORT_SESSION_TTL_SECS: i64 = 12 * 3600;

/// Create a full session for `user_id`; returns the raw cookie token.
pub async fn create<C: ConnectionTrait>(
    db: &C,
    user_id: i32,
    client: &ClientInfo,
) -> AppResult<String> {
    create_with_ttl(db, user_id, client, SESSION_TTL_SECS).await
}

pub async fn create_with_ttl<C: ConnectionTrait>(
    db: &C,
    user_id: i32,
    client: &ClientInfo,
    ttl: i64,
) -> AppResult<String> {
    insert(
        db,
        user_id,
        ttl,
        client.ip.clone(),
        client.user_agent.clone(),
    )
    .await
}

/// `Set-Cookie` value for a session/pre-2FA cookie. `max_age = 0` clears it.
pub fn cookie(name: &str, value: &str, max_age: i64, secure: bool) -> String {
    format!(
        "{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{}",
        if secure { "; Secure" } else { "" }
    )
}

/// Create a pending-2FA session; returns the raw cookie token.
pub async fn create_pre_2fa<C: ConnectionTrait>(
    db: &C,
    user_id: i32,
    client: &ClientInfo,
) -> AppResult<String> {
    insert(
        db,
        user_id,
        PRE_2FA_TTL_SECS,
        client.ip.clone(),
        Some(PRE_2FA_MARKER.to_string()),
    )
    .await
}

async fn insert<C: ConnectionTrait>(
    db: &C,
    user_id: i32,
    ttl: i64,
    ip: Option<String>,
    user_agent: Option<String>,
) -> AppResult<String> {
    let token = crate::utils::crypto::random_hex(32);
    let now = now();
    sessions::ActiveModel {
        id: Set(hash_token(&token)),
        user_id: Set(user_id),
        created_at: Set(now),
        expires_at: Set(now + ttl),
        last_seen_at: Set(now),
        ip: Set(crate::utils::client_ip::store_ip(ip.as_deref()).map(|s| truncate(s, 64))),
        user_agent: Set(user_agent.map(|s| truncate(s, 512))),
    }
    .insert(db)
    .await?;
    Ok(token)
}

fn truncate(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut cut = max;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
    }
    s
}

/// A resolved full session.
pub struct Resolved {
    pub session_id: String,
    pub user: login::Model,
    /// Set when the sliding expiry was just extended: the new lifetime in
    /// seconds, so the caller can refresh the cookie's `Max-Age` to match.
    pub refreshed_ttl: Option<i64>,
}

/// Resolve a full-session cookie token. Expired or pending-2FA sessions are
/// rejected. Sliding expiry is applied.
pub async fn resolve<C: ConnectionTrait>(db: &C, token: &str) -> AppResult<Option<Resolved>> {
    let Some((row, user)) = lookup(db, token).await? else {
        return Ok(None);
    };
    if row.user_agent.as_deref() == Some(PRE_2FA_MARKER) {
        return Ok(None);
    }
    let now = now();
    if now - row.last_seen_at >= TOUCH_INTERVAL_SECS {
        let id = row.id.clone();
        // Keep the session's original lifetime class (remember-me or short).
        let window = if row.expires_at - row.last_seen_at > SHORT_SESSION_TTL_SECS {
            SESSION_TTL_SECS
        } else {
            SHORT_SESSION_TTL_SECS
        };
        let mut active: sessions::ActiveModel = row.into();
        active.last_seen_at = Set(now);
        active.expires_at = Set(now + window);
        active.update(db).await?;
        return Ok(Some(Resolved {
            session_id: id,
            user,
            refreshed_ttl: Some(window),
        }));
    }
    Ok(Some(Resolved {
        session_id: row.id,
        user,
        refreshed_ttl: None,
    }))
}

/// Consume a pending-2FA token, returning its user (the row is deleted so a
/// token can only be exchanged once).
pub async fn take_pre_2fa<C: ConnectionTrait>(
    db: &C,
    token: &str,
) -> AppResult<Option<login::Model>> {
    let Some((row, user)) = lookup(db, token).await? else {
        return Ok(None);
    };
    if row.user_agent.as_deref() != Some(PRE_2FA_MARKER) {
        return Ok(None);
    }
    Ok(Some(user))
}

/// Peek at a pending-2FA token without consuming it (for retries on a wrong
/// code).
pub async fn peek_pre_2fa<C: ConnectionTrait>(
    db: &C,
    token: &str,
) -> AppResult<Option<login::Model>> {
    let id = hash_token(token);
    let Some(row) = sessions::Entity::find_by_id(id).one(db).await? else {
        return Ok(None);
    };
    if row.expires_at < now() || row.user_agent.as_deref() != Some(PRE_2FA_MARKER) {
        return Ok(None);
    }
    Ok(login::Entity::find_by_id(row.user_id).one(db).await?)
}

async fn lookup<C: ConnectionTrait>(
    db: &C,
    token: &str,
) -> AppResult<Option<(sessions::Model, login::Model)>> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(None);
    }
    let id = hash_token(token);
    let Some(row) = sessions::Entity::find_by_id(id.clone()).one(db).await? else {
        return Ok(None);
    };
    if row.expires_at < now() {
        sessions::Entity::delete_by_id(id).exec(db).await?;
        return Ok(None);
    }
    let Some(user) = login::Entity::find_by_id(row.user_id).one(db).await? else {
        sessions::Entity::delete_by_id(id).exec(db).await?;
        return Ok(None);
    };
    if row.user_agent.as_deref() == Some(PRE_2FA_MARKER) {
        // single use
        sessions::Entity::delete_by_id(row.id.clone())
            .exec(db)
            .await?;
    }
    Ok(Some((row, user)))
}

/// Revoke the session holding `token` (logout).
pub async fn revoke_token<C: ConnectionTrait>(db: &C, token: &str) -> AppResult<()> {
    sessions::Entity::delete_by_id(hash_token(token))
        .exec(db)
        .await?;
    Ok(())
}

/// Revoke one of `user_id`'s sessions by its id. Returns whether a row was
/// deleted (false also when the session belongs to someone else).
pub async fn revoke<C: ConnectionTrait>(db: &C, user_id: i32, session_id: &str) -> AppResult<bool> {
    let res = sessions::Entity::delete_many()
        .filter(sessions::Column::Id.eq(session_id))
        .filter(sessions::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(res.rows_affected > 0)
}

/// Revoke every session of `user_id`, optionally keeping one.
pub async fn revoke_all<C: ConnectionTrait>(
    db: &C,
    user_id: i32,
    except: Option<&str>,
) -> AppResult<u64> {
    let mut q = sessions::Entity::delete_many().filter(sessions::Column::UserId.eq(user_id));
    if let Some(keep) = except {
        q = q.filter(sessions::Column::Id.ne(keep));
    }
    Ok(q.exec(db).await?.rows_affected)
}

/// Active (non-expired, fully authenticated) sessions of `user_id`.
pub async fn list<C: ConnectionTrait>(db: &C, user_id: i32) -> AppResult<Vec<sessions::Model>> {
    Ok(sessions::Entity::find()
        .filter(sessions::Column::UserId.eq(user_id))
        .filter(sessions::Column::ExpiresAt.gte(now()))
        .order_by_desc(sessions::Column::LastSeenAt)
        .all(db)
        .await?
        .into_iter()
        .filter(|s| s.user_agent.as_deref() != Some(PRE_2FA_MARKER))
        .collect())
}

/// Delete expired rows; called periodically by the scheduler.
pub async fn purge_expired<C: ConnectionTrait>(db: &C) -> AppResult<u64> {
    Ok(sessions::Entity::delete_many()
        .filter(sessions::Column::ExpiresAt.lt(now()))
        .exec(db)
        .await?
        .rows_affected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_hash_is_stable_and_hex() {
        let h = hash_token("abc");
        assert_eq!(h.len(), 64);
        assert_eq!(h, hash_token("abc"));
        assert_ne!(h, hash_token("abd"));
    }

    #[test]
    fn truncate_respects_char_boundaries() {
        assert_eq!(truncate("héllo".into(), 2), "h");
        assert_eq!(truncate("abc".into(), 10), "abc");
    }
}
