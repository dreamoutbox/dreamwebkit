/// Policy controlling behavior when Redis operations fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CacheFailurePolicy {
    /// Log the Redis failure and fall back to executing the loader or bypassing the cache.
    #[default]
    FailOpen,
    /// Propagate the Redis error to the caller instead of falling back.
    FailClosed,
}
