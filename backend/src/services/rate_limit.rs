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
/// Password-reset requests: 5 per hour per ip.
static RESET: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(5, Duration::from_secs(3600)));
/// Public subscribe / unsubscribe / data-deletion: 30 per 10 minutes per ip.
static PUBLIC: LazyLock<DefaultKeyedRateLimiter<String>> =
    LazyLock::new(|| limiter(30, Duration::from_secs(600)));

pub enum Bucket {
    Login,
    PasswordReset,
    Public,
}

/// `Err(RateLimited)` when `key` exhausted its budget in `bucket`.
pub fn check(bucket: Bucket, key: &str) -> AppResult<()> {
    let l = match bucket {
        Bucket::Login => &*LOGIN,
        Bucket::PasswordReset => &*RESET,
        Bucket::Public => &*PUBLIC,
    };
    l.check_key(&key.to_ascii_lowercase())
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
}
