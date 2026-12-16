use thiserror::Error;

/// Errors returned when configuring, connecting to, or using [`crate::CacheService`].
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RedisError {
    /// Failed to establish or maintain a connection to Redis.
    #[error("redis connection error: {0}")]
    Connection(String),

    /// A Redis command failed during execution.
    #[error("redis command error: {0}")]
    Command(String),

    /// Serializing or deserializing a cached payload failed.
    #[error("cache serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Cache or Redis configuration is invalid.
    #[error("invalid redis configuration: {0}")]
    InvalidConfig(String),

    /// Unexpected backend error from the underlying Redis driver.
    #[error("redis backend error: {0}")]
    Backend(String),
}

impl From<redis::RedisError> for RedisError {
    fn from(err: redis::RedisError) -> Self {
        if err.is_connection_refusal() || err.is_connection_dropped() || err.is_io_error() {
            Self::Connection(err.to_string())
        } else if err.is_cluster_error() {
            Self::Backend(err.to_string())
        } else {
            Self::Command(err.to_string())
        }
    }
}
