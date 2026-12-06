//! Resolve the [`Actor`] for an incoming HTTP request.
//!
//! Two credentials are accepted:
//! - `X-Api-Key: <key>` or `Authorization: Bearer <key>` (API clients, MCP).
//! - the `mailer_session` cookie (browser), which additionally requires CSRF
//!   protection via [`check_csrf`] on state-changing requests.

use poem::http::{HeaderMap, Method, header};
use sea_orm::ConnectionTrait;

use super::sessions::{self, SESSION_COOKIE};
use super::{Actor, ActorKind};
use crate::utils::errors::{AppError, AppResult};

/// Header carrying the API key.
pub const API_KEY_HEADER: &str = "x-api-key";
/// Header a browser client must send with cookie-authenticated requests.
/// Cross-site pages cannot set custom headers without a CORS preflight,
/// which the backend never grants.
pub const CSRF_HEADER: &str = "x-mailer-csrf";

/// Extract an API key from `X-Api-Key` or `Authorization: Bearer`.
pub fn api_key_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(v) = headers.get(API_KEY_HEADER).and_then(|v| v.to_str().ok()) {
        let v = v.trim();
        if !v.is_empty() {
            return Some(v.to_string());
        }
    }
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

/// Value of cookie `name` from the `Cookie` header(s).
pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.trim().to_string())
}

/// How the request authenticated, before CSRF checks.
pub enum Credential {
    ApiKey(String),
    Session(String),
    None,
}

pub fn credential(headers: &HeaderMap) -> Credential {
    if let Some(k) = api_key_from_headers(headers) {
        Credential::ApiKey(k)
    } else if let Some(t) = cookie_value(headers, SESSION_COOKIE) {
        Credential::Session(t)
    } else {
        Credential::None
    }
}

/// Resolve the actor, or `Ok(None)` for anonymous requests. A presented but
/// invalid API key is an error (`Unauthorized`); an invalid/expired session
/// cookie is treated as anonymous.
pub async fn resolve_actor<C: ConnectionTrait>(
    db: &C,
    headers: &HeaderMap,
) -> AppResult<Option<Actor>> {
    Ok(resolve_actor_refreshing(db, headers).await?.0)
}

/// [`resolve_actor`], also returning the session's new lifetime when its
/// sliding expiry was just extended (see [`sessions::Resolved`]).
pub async fn resolve_actor_refreshing<C: ConnectionTrait>(
    db: &C,
    headers: &HeaderMap,
) -> AppResult<(Option<Actor>, Option<i64>)> {
    match credential(headers) {
        Credential::ApiKey(key) => crate::services::api_keys::actor_for_key(db, &key)
            .await?
            .map(|a| (Some(a), None))
            .ok_or(AppError::Unauthorized),
        Credential::Session(token) => match sessions::resolve(db, &token).await? {
            Some(r) => Ok((
                Some(Actor::from_user(
                    &r.user,
                    ActorKind::Session {
                        session_id: r.session_id,
                    },
                )),
                r.refreshed_ttl,
            )),
            None => Ok((None, None)),
        },
        Credential::None => Ok((None, None)),
    }
}

/// CSRF defence for cookie-authenticated, state-changing requests: require
/// the custom [`CSRF_HEADER`] and, when an `Origin` header is present, that it
/// matches one of `allowed_origins`. API-key requests are exempt (browsers
/// never attach them automatically).
pub fn check_csrf(
    method: &Method,
    headers: &HeaderMap,
    allowed_origins: &[String],
) -> AppResult<()> {
    if matches!(credential(headers), Credential::ApiKey(_)) {
        return Ok(());
    }
    // CSRF abuses credentials the browser attaches on its own. Without a
    // session or pending-2FA cookie there is nothing to abuse (anonymous
    // public operations, schema introspection).
    if cookie_value(headers, SESSION_COOKIE).is_none()
        && cookie_value(headers, super::sessions::PRE_2FA_COOKIE).is_none()
    {
        return Ok(());
    }
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }
    if headers.get(CSRF_HEADER).is_none() {
        return Err(AppError::Forbidden);
    }
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let origin = origin.trim_end_matches('/');
        if !allowed_origins
            .iter()
            .any(|o| o.trim_end_matches('/').eq_ignore_ascii_case(origin))
        {
            return Err(AppError::Forbidden);
        }
    }
    Ok(())
}

/// Origin (scheme://host[:port]) of a URL such as `APP_URL`.
pub fn origin_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    Some(u.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;
    use poem::http::HeaderValue;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.append(*k, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn api_key_sources() {
        assert_eq!(
            api_key_from_headers(&headers(&[("x-api-key", " k1 ")])).as_deref(),
            Some("k1")
        );
        assert_eq!(
            api_key_from_headers(&headers(&[("authorization", "Bearer k2")])).as_deref(),
            Some("k2")
        );
        assert!(api_key_from_headers(&headers(&[("authorization", "Basic x")])).is_none());
    }

    #[test]
    fn cookie_parsing() {
        let h = headers(&[("cookie", "a=1; mailer_session=abc; b=2")]);
        assert_eq!(cookie_value(&h, "mailer_session").as_deref(), Some("abc"));
        assert!(cookie_value(&h, "missing").is_none());
    }

    #[test]
    fn csrf_rules() {
        let allowed = vec!["http://localhost:3000".to_string()];
        let post = Method::POST;
        // cookie without header → forbidden
        let h = headers(&[("cookie", "mailer_session=x")]);
        assert!(check_csrf(&post, &h, &allowed).is_err());
        // header + matching origin → ok
        let h = headers(&[
            ("cookie", "mailer_session=x"),
            ("x-mailer-csrf", "1"),
            ("origin", "http://localhost:3000"),
        ]);
        assert!(check_csrf(&post, &h, &allowed).is_ok());
        // header + foreign origin → forbidden
        let h = headers(&[
            ("cookie", "mailer_session=x"),
            ("x-mailer-csrf", "1"),
            ("origin", "https://evil.example"),
        ]);
        assert!(check_csrf(&post, &h, &allowed).is_err());
        // api key → exempt
        let h = headers(&[("x-api-key", "k")]);
        assert!(check_csrf(&post, &h, &allowed).is_ok());
        // GET → exempt
        assert!(check_csrf(&Method::GET, &headers(&[]), &allowed).is_ok());
        // no cookie (anonymous) → exempt
        assert!(check_csrf(&post, &headers(&[]), &allowed).is_ok());
        // pending-2FA cookie without header → forbidden
        let h = headers(&[("cookie", "mailer_pre_2fa=x")]);
        assert!(check_csrf(&post, &h, &allowed).is_err());
    }

    #[test]
    fn origin_extraction() {
        assert_eq!(
            origin_of("https://mail.example.com/app").as_deref(),
            Some("https://mail.example.com")
        );
        assert_eq!(
            origin_of("http://localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
    }
}
