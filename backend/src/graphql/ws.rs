//! WebSocket (GraphQL subscription) limits:
//!
//! - [`SubscriptionSlot`]: at most [`MAX_SUBSCRIPTIONS_PER_USER`] concurrent
//!   subscriptions per user, across sockets, sessions and API keys.
//! - [`REVALIDATE_EVERY`]: how often an open socket re-checks its session or
//!   API key; the socket is closed once it was revoked or expired.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use crate::auth::Actor;
use crate::utils::errors::{AppError, AppResult};

pub const MAX_SUBSCRIPTIONS_PER_USER: usize = 10;
pub const REVALIDATE_EVERY: Duration = Duration::from_secs(60);

static ACTIVE: LazyLock<Mutex<HashMap<i32, usize>>> = LazyLock::new(Default::default);

/// One of the user's concurrent subscriptions; released on drop (when the
/// stream ends or the socket closes).
#[derive(Debug)]
pub struct SubscriptionSlot {
    user_id: i32,
}

impl SubscriptionSlot {
    /// `Err(RateLimited)` when the user already holds the maximum.
    pub fn acquire(actor: &Actor) -> AppResult<Self> {
        Self::acquire_for(actor.user_id, MAX_SUBSCRIPTIONS_PER_USER)
    }

    fn acquire_for(user_id: i32, max: usize) -> AppResult<Self> {
        let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        let n = active.entry(user_id).or_default();
        if *n >= max {
            return Err(AppError::RateLimited);
        }
        *n += 1;
        Ok(Self { user_id })
    }
}

impl Drop for SubscriptionSlot {
    fn drop(&mut self) {
        let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = active.get_mut(&self.user_id) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                active.remove(&self.user_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_capped_and_released() {
        let user = -4242;
        let held: Vec<_> = (0..3)
            .map(|_| SubscriptionSlot::acquire_for(user, 3).unwrap())
            .collect();
        assert!(matches!(
            SubscriptionSlot::acquire_for(user, 3),
            Err(AppError::RateLimited)
        ));
        // Another user is unaffected.
        let _other = SubscriptionSlot::acquire_for(user - 1, 3).unwrap();
        drop(held);
        let _again = SubscriptionSlot::acquire_for(user, 3).unwrap();
        assert_eq!(ACTIVE.lock().unwrap().get(&user), Some(&1));
    }
}
