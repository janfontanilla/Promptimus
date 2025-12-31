use std::time::{Duration, Instant};
use std::sync::Mutex;
use anyhow::{Result, anyhow};

/// Rate limiter to prevent API abuse
pub struct RateLimiter {
    last_request: Mutex<Option<Instant>>,
    cooldown: Duration,
}

impl RateLimiter {
    /// Create a new rate limiter with specified cooldown duration
    pub fn new(cooldown_secs: u64) -> Self {
        RateLimiter {
            last_request: Mutex::new(None),
            cooldown: Duration::from_secs(cooldown_secs),
        }
    }

    /// Check if request is allowed and update last request time
    /// Returns Ok(()) if allowed, Err with remaining wait time if denied
    pub fn check_and_update(&self) -> Result<()> {
        let mut last = self.last_request.lock().unwrap();

        if let Some(last_time) = *last {
            let elapsed = last_time.elapsed();

            if elapsed < self.cooldown {
                let remaining = self.cooldown - elapsed;
                return Err(anyhow!(
                    "Please wait {} seconds before making another request",
                    remaining.as_secs() + 1
                ));
            }
        }

        // Update last request time
        *last = Some(Instant::now());
        Ok(())
    }

    /// Get remaining cooldown time in seconds (0 if ready)
    pub fn remaining_cooldown(&self) -> u64 {
        let last = self.last_request.lock().unwrap();

        if let Some(last_time) = *last {
            let elapsed = last_time.elapsed();

            if elapsed < self.cooldown {
                let remaining = self.cooldown - elapsed;
                return remaining.as_secs() + 1;
            }
        }

        0
    }

    /// Reset the rate limiter (for testing or admin override)
    pub fn reset(&self) {
        let mut last = self.last_request.lock().unwrap();
        *last = None;
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        // Default: 3-second cooldown
        RateLimiter::new(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_rate_limiter_allows_first_request() {
        let limiter = RateLimiter::new(2);
        assert!(limiter.check_and_update().is_ok());
    }

    #[test]
    fn test_rate_limiter_blocks_rapid_requests() {
        let limiter = RateLimiter::new(2);

        // First request OK
        assert!(limiter.check_and_update().is_ok());

        // Immediate second request blocked
        assert!(limiter.check_and_update().is_err());
    }

    #[test]
    fn test_rate_limiter_allows_after_cooldown() {
        let limiter = RateLimiter::new(1);

        // First request
        assert!(limiter.check_and_update().is_ok());

        // Wait for cooldown
        thread::sleep(Duration::from_millis(1100));

        // Second request OK
        assert!(limiter.check_and_update().is_ok());
    }

    #[test]
    fn test_remaining_cooldown() {
        let limiter = RateLimiter::new(5);

        // No request yet
        assert_eq!(limiter.remaining_cooldown(), 0);

        // Make request
        limiter.check_and_update().unwrap();

        // Should have cooldown remaining
        let remaining = limiter.remaining_cooldown();
        assert!(remaining > 0 && remaining <= 5);
    }

    #[test]
    fn test_reset() {
        let limiter = RateLimiter::new(10);

        // Make request
        limiter.check_and_update().unwrap();

        // Would be blocked
        assert!(limiter.check_and_update().is_err());

        // Reset
        limiter.reset();

        // Now allowed
        assert!(limiter.check_and_update().is_ok());
    }
}
