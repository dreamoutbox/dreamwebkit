//! Redis caching service with TTL jitter, singleflight stampede protection,
//! negative caching, tag/prefix invalidation, and optional Axum response caching.

#[cfg(feature = "axum")]
pub mod axum;
mod cache_config;
mod cache_failure_policy;
mod cache_options;
mod cache_service;
mod cached_entry;
mod error;
mod redis_config;
mod singleflight;

pub use cache_config::CacheConfig;
pub use cache_failure_policy::CacheFailurePolicy;
pub use cache_options::CacheOptions;
pub use cache_service::CacheService;
pub use error::RedisError;
pub use redis_config::RedisConfig;
