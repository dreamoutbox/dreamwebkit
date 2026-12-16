use std::time::Duration;

/// Per-entry options for storing items in [`crate::CacheService`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheOptions {
    /// Optional TTL overriding [`crate::CacheConfig::default_ttl`].
    pub ttl: Option<Duration>,
    /// Logical invalidation tags associated with this cache entry.
    pub tags: Vec<String>,
}

impl CacheOptions {
    /// Creates empty options using the service's default TTL and no tags.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the entry time-to-live.
    #[must_use]
    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = Some(ttl);
        self
    }

    /// Attaches a single invalidation tag to the entry.
    #[must_use]
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Appends multiple invalidation tags to the entry.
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
