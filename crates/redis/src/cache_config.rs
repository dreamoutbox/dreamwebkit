use std::time::Duration;

use crate::{CacheFailurePolicy, RedisError};

const DEFAULT_KEY_PREFIX: &str = "dreamwebkit:";
const DEFAULT_TTL_SECS: u64 = 60;
const DEFAULT_TTL_JITTER_RATIO: f64 = 0.1;
const DEFAULT_MAX_RESPONSE_BODY_BYTES: usize = 1024 * 1024;

/// Global configuration for [`crate::CacheService`].
#[derive(Debug, Clone, PartialEq)]
pub struct CacheConfig {
    /// Prefix prepended to all keys and tag sets stored in Redis.
    pub key_prefix: String,
    /// Default time-to-live applied when an entry does not specify a custom TTL.
    pub default_ttl: Duration,
    /// Fractional jitter applied to TTLs (`0.0..=1.0`) to spread out expirations.
    pub ttl_jitter_ratio: f64,
    /// Maximum HTTP response body size (in bytes) eligible for response caching.
    pub max_response_body_bytes: usize,
    /// Behavior when Redis reads or writes fail.
    pub failure_policy: CacheFailurePolicy,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            key_prefix: DEFAULT_KEY_PREFIX.to_owned(),
            default_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            ttl_jitter_ratio: DEFAULT_TTL_JITTER_RATIO,
            max_response_body_bytes: DEFAULT_MAX_RESPONSE_BODY_BYTES,
            failure_policy: CacheFailurePolicy::default(),
        }
    }
}

impl CacheConfig {
    /// Creates a new configuration with sensible local and production defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the prefix prepended to all keys and tag sets stored in Redis.
    #[must_use]
    pub fn with_key_prefix(mut self, key_prefix: impl Into<String>) -> Self {
        self.key_prefix = key_prefix.into();
        self
    }

    /// Sets the default TTL applied when an entry does not override it.
    #[must_use]
    pub fn with_default_ttl(mut self, default_ttl: Duration) -> Self {
        self.default_ttl = default_ttl;
        self
    }

    /// Sets the fractional TTL jitter ratio (`0.0..=1.0`).
    #[must_use]
    pub fn with_ttl_jitter_ratio(mut self, ttl_jitter_ratio: f64) -> Self {
        self.ttl_jitter_ratio = ttl_jitter_ratio;
        self
    }

    /// Sets the maximum HTTP response body size eligible for response caching.
    #[must_use]
    pub fn with_max_response_body_bytes(mut self, max_response_body_bytes: usize) -> Self {
        self.max_response_body_bytes = max_response_body_bytes;
        self
    }

    /// Sets the failure policy when Redis commands fail.
    #[must_use]
    pub fn with_failure_policy(mut self, failure_policy: CacheFailurePolicy) -> Self {
        self.failure_policy = failure_policy;
        self
    }

    pub(crate) fn validate(&self) -> Result<(), RedisError> {
        if self.default_ttl.is_zero() {
            return Err(RedisError::InvalidConfig(
                "default_ttl must be greater than zero".to_owned(),
            ));
        }
        if !self.ttl_jitter_ratio.is_finite() || !(0.0..=1.0).contains(&self.ttl_jitter_ratio) {
            return Err(RedisError::InvalidConfig(
                "ttl_jitter_ratio must be finite and within 0.0..=1.0".to_owned(),
            ));
        }
        Ok(())
    }
}
