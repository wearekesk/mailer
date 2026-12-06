//! In-process rate limiting for credential checks and public endpoints.
//!
//! Keyed GCRA limiters (governor). Limits are per process; with several
//! backend replicas the effective limit scales accordingly, which is
//! acceptable for brute-force protection.

use std::num::NonZeroU32;
use std::sync::LazyLock;
use std::time::Duration;

use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};

use crate::utils::errors::{AppError, AppResult};

fn limiter(burst: u32, per: Duration) -> DefaultKeyedRateLimiter<String> {
    let burst = NonZeroU32::new(burst).expect("burst > 0");
    let quota = Quota::with_period(per / burst.get())
        .expect("period > 0")
        .allow_burst(burst);
    RateLimiter::keyed(quota)
}

/// Password/2FA attempts: 10 per 15 minutes per (ip, identity).
static LOGIN: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(10, Duration::from_secs(15 * 60)));
/// Password attempts per account, from any IP: 20 per 15 minutes per
/// normalized email (client IPs can be spoofed or rotated).
static LOGIN_ACCOUNT: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(20, Duration::from_secs(15 * 60)));
/// 2FA code attempts per user, from any IP or pending-login token: 10 per
/// 15 minutes per `login.id`.
static TWO_FACTOR: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(10, Duration::from_secs(15 * 60)));
/// Password-reset requests: 5 per hour per (ip, email) and per email.
static RESET: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(5, Duration::from_secs(3600)));
/// Public subscribe / unsubscribe / data-deletion: 30 per 10 minutes per ip.
static PUBLIC: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(30, Duration::from_secs(600)));

pub enum Bucket {
    /// Keyed by (client ip, identity).
    Login,
    /// Keyed by the normalized login email alone.
    LoginAccount,
    /// Keyed by the user id alone.
    TwoFactor,
    PasswordReset,
    Public,
}

fn limiter_for(bucket: Bucket) -> &'static DefaultKeyedRateLimiter<String> {
    match bucket {
        Bucket::Login => &LOGIN,
        Bucket::LoginAccount => &LOGIN_ACCOUNT,
        Bucket::TwoFactor => &TWO_FACTOR,
        Bucket::PasswordReset => &RESET,
        Bucket::Public => &PUBLIC,
    }
}

/// Key for [`Bucket::LoginAccount`]: the trimmed, lower-cased email.
pub fn account_key(email: &str) -> String {
    format!("account|{}", email.trim().to_lowercase())
}

/// Key for [`Bucket::TwoFactor`].
pub fn user_key(user_id: i32) -> String {
    format!("user|{user_id}")
}

/// Drop idle keys from every limiter (keys whose state equals a fresh
/// one), so memory stays bounded. Called periodically by the scheduler.
pub fn retain_recent() {
    for l in [&*LOGIN, &*LOGIN_ACCOUNT, &*TWO_FACTOR, &*RESET, &*PUBLIC] {
        l.retain_recent();
        l.shrink_to_fit();
    }
}

/// Keys currently held across limiters (for tests and diagnostics).
pub fn len() -> usize {
    [&*LOGIN, &*LOGIN_ACCOUNT, &*TWO_FACTOR, &*RESET, &*PUBLIC]
        .iter()
        .map(|l| l.len())
        .sum()
}

/// `Err(RateLimited)` when `key` exhausted its budget in `bucket`.
pub fn check(bucket: Bucket, key: &str) -> AppResult<()> {
    limiter_for(bucket)
        .check_key(&key.to_ascii_lowercase())
        .map_err(|_| AppError::RateLimited)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_bucket_exhausts() {
        let key = format!("test-{}", crate::utils::crypto::random_hex(8));
        for _ in 0..10 {
            assert!(check(Bucket::Login, &key).is_ok());
        }
        assert!(matches!(
            check(Bucket::Login, &key),
            Err(AppError::RateLimited)
        ));
    }

    /// The per-account bucket ignores the client IP and normalizes the
    /// email, so rotating (or spoofing) IPs doesn't buy more guesses.
    #[test]
    fn per_account_bucket_is_ip_independent() {
        let email = format!("Victim-{}@Example.com", crate::utils::crypto::random_hex(6));
        for i in 0..20 {
            // A fresh IP every attempt passes the (ip, email) bucket…
            assert!(check(Bucket::Login, &format!("203.0.113.{i}|{email}")).is_ok());
            let variant = if i % 2 == 0 {
                email.to_lowercase()
            } else {
                format!("  {email} ")
            };
            assert!(check(Bucket::LoginAccount, &account_key(&variant)).is_ok());
        }
        // …but the account bucket is exhausted.
        assert!(matches!(
            check(Bucket::LoginAccount, &account_key(&email)),
            Err(AppError::RateLimited)
        ));
    }

    #[test]
    fn two_factor_bucket_is_per_user() {
        let id = 1_000_000 + (std::process::id() as i32 % 1000);
        for _ in 0..10 {
            assert!(check(Bucket::TwoFactor, &user_key(id)).is_ok());
        }
        assert!(matches!(
            check(Bucket::TwoFactor, &user_key(id)),
            Err(AppError::RateLimited)
        ));
        assert!(check(Bucket::TwoFactor, &user_key(id + 1)).is_ok());
    }

    /// Sweeping keeps keys that are still limited (only idle, fully
    /// replenished keys are dropped).
    #[test]
    fn sweep_keeps_active_keys() {
        let key = format!("sweep-{}", crate::utils::crypto::random_hex(8));
        for _ in 0..10 {
            check(Bucket::Login, &key).unwrap();
        }
        assert!(len() > 0);
        retain_recent();
        assert!(matches!(
            check(Bucket::Login, &key),
            Err(AppError::RateLimited)
        ));
    }
}
