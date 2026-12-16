use std::env;

use crate::RedisError;

/// Connection settings for a Redis server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedisConfig {
    /// Redis connection URI (e.g. `redis://:password@localhost:6379`).
    pub url: String,
}

impl RedisConfig {
    /// Creates a new configuration from a Redis connection URL.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }

    /// Loads a [`RedisConfig`] from the `REDIS_URL` environment variable.
    ///
    /// Returns [`RedisError::InvalidConfig`] if `REDIS_URL` is unset or empty.
    pub fn from_env() -> Result<Self, RedisError> {
        let url = env::var("REDIS_URL")
            .map_err(|_| RedisError::InvalidConfig("REDIS_URL is not set".to_owned()))?;
        if url.trim().is_empty() {
            return Err(RedisError::InvalidConfig(
                "REDIS_URL cannot be empty".to_owned(),
            ));
        }
        Ok(Self { url })
    }

    /// Returns the configured Redis connection URL.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
}
