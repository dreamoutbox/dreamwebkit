use std::time::Duration;

use crate::axum::CacheKeyStrategy;

/// Per-route configuration for the [`crate::axum::cache_response`] middleware.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResponseCacheOptions {
    /// Optional TTL overriding [`crate::CacheConfig::default_ttl`].
    pub ttl: Option<Duration>,
    /// Strategy used to derive cache keys from incoming HTTP requests.
    pub key_strategy: CacheKeyStrategy,
    /// Logical invalidation tags attached to cached HTTP responses.
    pub tags: Vec<String>,
}

impl ResponseCacheOptions {
    /// Creates default options (`Public` strategy, default service TTL, no tags).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the cached response TTL.
    #[must_use]
    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = Some(ttl);
        self
    }

    /// Sets the cache key derivation strategy.
    #[must_use]
    pub fn with_key_strategy(mut self, key_strategy: CacheKeyStrategy) -> Self {
        self.key_strategy = key_strategy;
        self
    }

    /// Attaches a single invalidation tag to cached HTTP responses.
    #[must_use]
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Appends multiple invalidation tags to cached HTTP responses.
    #[must_use]
    pub fn with_tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.tags.extend(tags.into_iter().map(Into::into));
        self
    }
}
