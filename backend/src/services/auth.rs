//! Credentials: password hashing (argon2id), login, TOTP 2FA, password reset,
//! API keys. Account self-service for an authenticated [`Actor`] lives in
//! [`crate::services::account`].

use argon2::password_hash::{PasswordHash, SaltString, rand_core::OsRng};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
};
use sha2::{Digest, Sha256};
use totp_rs::{Algorithm, Builder, Secret, Totp};

use crate::database::entities::login;
use crate::utils::errors::{AppError, AppResult};

pub const MIN_PASSWORD_LEN: usize = 8;
/// Password-reset tokens are valid for one hour.
const RESET_TTL_SECS: i64 = 3600;

// ── Password hashing (argon2id) ──────────────────────────────────────────────

pub fn hash_password(plaintext: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(plaintext.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("argon2 hash failed: {e}")))
}

/// `false` for a malformed stored hash or a wrong password (never panics).
pub fn verify_password(plaintext: &str, stored: &str) -> bool {
    PasswordHash::new(stored)
        .map(|parsed| {
            Argon2::default()
                .verify_password(plaintext.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn validate_new_password(pw: &str) -> AppResult<()> {
    if pw.chars().count() < MIN_PASSWORD_LEN {
        return Err(AppError::validation(
            "password",
            format!("Password must be at least {MIN_PASSWORD_LEN} characters"),
        ));
    }
    Ok(())
}

// ── Login ────────────────────────────────────────────────────────────────────

pub enum LoginOutcome {
    Invalid,
    Authenticated(login::Model),
    NeedsTwoFactor(login::Model),
}

/// A precomputed hash so unknown emails cost the same as wrong passwords.
static DUMMY_HASH: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| hash_password("dummy-password-for-timing").unwrap_or_default());

pub async fn login<C: ConnectionTrait>(
    db: &C,
    email: &str,
    password: &str,
) -> AppResult<LoginOutcome> {
    let user = login::Entity::find()
        .filter(login::Column::Username.eq(email.trim()))
        .one(db)
        .await?;
    let Some(user) = user else {
        let _ = verify_password(password, &DUMMY_HASH);
        return Ok(LoginOutcome::Invalid);
    };
    if !verify_password(password, user.password.as_deref().unwrap_or("")) {
        return Ok(LoginOutcome::Invalid);
    }
    // A successful login invalidates any outstanding reset token.
    if !user.reset_password_key.as_deref().unwrap_or("").is_empty() {
        let mut active: login::ActiveModel = user.clone().into();
        active.reset_password_key = Set(Some(String::new()));
        active.update(db).await?;
    }
    if two_factor_enabled(&user) {
        Ok(LoginOutcome::NeedsTwoFactor(user))
    } else {
        Ok(LoginOutcome::Authenticated(user))
    }
}

pub fn two_factor_enabled(user: &login::Model) -> bool {
    user.auth_enabled.unwrap_or(0) == 1 && !user.auth_key.as_deref().unwrap_or("").is_empty()
}

pub async fn find_user<C: ConnectionTrait>(
    db: &C,
    user_id: i32,
) -> AppResult<Option<login::Model>> {
    Ok(login::Entity::find_by_id(user_id).one(db).await?)
}

// ── TOTP ─────────────────────────────────────────────────────────────────────

fn build_totp(secret_base32: &str, account: &str, issuer: &str) -> Option<Totp> {
    let secret = Secret::try_from_base32(secret_base32.trim()).ok()?;
    Some(
        Builder::new()
            .with_algorithm(Algorithm::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_step_duration(30)
            .with_secret(secret)
            .with_account_name(account)
            .with_issuer(Some(issuer))
            .build_noncompliant(),
    )
}

pub fn verify_totp(secret_base32: &str, code: &str) -> bool {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    build_totp(secret_base32, "user", "Mailer")
        .map(|t| t.check_current(&code).is_some())
        .unwrap_or(false)
}

pub fn generate_totp_secret() -> String {
    Secret::generate().to_base32()
}

pub fn totp_provisioning_url(secret_base32: &str, account: &str, issuer: &str) -> Option<String> {
    build_totp(secret_base32, account, issuer)?.to_url().ok()
}

/// SVG QR code for an `otpauth://` URL.
pub fn qr_svg(otpauth_url: &str) -> Option<String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(otpauth_url.as_bytes()).ok()?;
    Some(
        code.render::<svg::Color>()
            .min_dimensions(220, 220)
            .light_color(svg::Color("#ffffff"))
            .dark_color(svg::Color("#0f172a"))
            .build(),
    )
}

// ── Password reset ───────────────────────────────────────────────────────────

fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// Create a reset token for `email`. Only its hash and expiry are stored on
/// the user's own row (`reset_password_key = "<sha256>:<expires>"`).
/// Returns `None` for unknown emails (callers must respond identically).
pub async fn request_password_reset<C: ConnectionTrait>(
    db: &C,
    email: &str,
) -> AppResult<Option<(String, login::Model)>> {
    let Some(user) = login::Entity::find()
        .filter(login::Column::Username.eq(email.trim()))
        .one(db)
        .await?
    else {
        return Ok(None);
    };
    let token = crate::utils::crypto::random_hex(32);
    let expires = chrono::Utc::now().timestamp() + RESET_TTL_SECS;
    let mut active: login::ActiveModel = user.clone().into();
    active.reset_password_key = Set(Some(format!("{}:{expires}", sha256_hex(&token))));
    active.update(db).await?;
    Ok(Some((token, user)))
}

/// Set a new password using a reset token. Returns the user on success.
pub async fn reset_password<C: ConnectionTrait>(
    db: &C,
    token: &str,
    new_password: &str,
) -> AppResult<login::Model> {
    validate_new_password(new_password)?;
    let invalid = || AppError::validation("token", "This reset link is invalid or has expired");
    let token = token.trim();
    if token.len() != 64 {
        return Err(invalid());
    }
    let hash = sha256_hex(token);
    let user = login::Entity::find()
        .filter(login::Column::ResetPasswordKey.starts_with(format!("{hash}:")))
        .one(db)
        .await?
        .ok_or_else(invalid)?;
    let expires: i64 = user
        .reset_password_key
        .as_deref()
        .and_then(|k| k.split_once(':'))
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0);
    if expires < chrono::Utc::now().timestamp() {
        return Err(invalid());
    }
    let mut active: login::ActiveModel = user.into();
    active.password = Set(Some(hash_password(new_password)?));
    active.reset_password_key = Set(Some(String::new()));
    Ok(active.update(db).await?)
}

// ── API keys ─────────────────────────────────────────────────────────────────

pub fn new_api_key() -> String {
    crate::utils::crypto::random_alphanumeric(40)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let h = hash_password("correct horse").unwrap();
        assert!(verify_password("correct horse", &h));
        assert!(!verify_password("wrong", &h));
        assert!(!verify_password("x", "not-a-hash"));
    }

    #[test]
    fn totp_roundtrip() {
        let secret = generate_totp_secret();
        let t = build_totp(&secret, "a@b.c", "Mailer").unwrap();
        let code = t.generate_current().to_string();
        assert!(verify_totp(&secret, &code));
        assert!(!verify_totp(&secret, "000000") || code == "000000");
        assert!(
            totp_provisioning_url(&secret, "a@b.c", "Mailer")
                .unwrap()
                .starts_with("otpauth://")
        );
    }

    #[test]
    fn new_password_rules() {
        assert!(validate_new_password("short").is_err());
        assert!(validate_new_password("long-enough").is_ok());
    }
}
