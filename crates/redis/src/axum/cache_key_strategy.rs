use http::HeaderName;

/// Strategy determining how incoming HTTP requests are mapped to Redis cache keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CacheKeyStrategy {
    /// Share cached responses across all callers for the same method and request URI.
    #[default]
    Public,
    /// Vary cached responses by the values of the specified request headers.
    VaryHeaders(Vec<HeaderName>),
    /// Partition cached responses per user based on a specific identity header.
    ///
    /// Requests missing the configured header (or carrying an empty value) bypass
    /// the cache so unauthenticated responses are never mixed into a shared bucket.
    PerUser {
        /// Request header containing the user or tenant identifier.
        header: HeaderName,
    },
}
