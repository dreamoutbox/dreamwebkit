use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use redis::Client;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::cached_entry::CachedEntry;
use crate::singleflight::{FlightAcquisition, Singleflight};
use crate::{CacheConfig, CacheFailurePolicy, CacheOptions, RedisConfig, RedisError};

const SCAN_COUNT: usize = 256;
const UNLINK_BATCH_SIZE: usize = 512;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(5);
const LAZY_CONNECT_TIMEOUT: Duration = Duration::from_millis(250);
const LAZY_RESPONSE_TIMEOUT: Duration = Duration::from_millis(500);

/// Redis caching service with key prefixing, TTL jitter, in-process singleflight
/// stampede protection, negative caching, and prefix/tag invalidation.
#[derive(Clone)]
pub struct CacheService {
    manager: ConnectionManager,
    config: CacheConfig,
    singleflight: Arc<Singleflight>,
}

impl CacheService {
    /// Connects to Redis and verifies an active connection via [`ConnectionManager`].
    pub async fn connect(
        redis_config: &RedisConfig,
        cache_config: CacheConfig,
    ) -> Result<Self, RedisError> {
        let client = build_client(redis_config, &cache_config)?;
        let manager_config = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(CONNECT_TIMEOUT))
            .set_response_timeout(Some(RESPONSE_TIMEOUT));
        let manager = ConnectionManager::new_with_config(client, manager_config).await?;
        Ok(Self {
            manager,
            config: cache_config,
            singleflight: Arc::new(Singleflight::new()),
        })
    }

    /// Creates a [`CacheService`] without blocking on the initial TCP connection.
    ///
    /// Useful for services configured with [`CacheFailurePolicy::FailOpen`] that
    /// should still start up when Redis is temporarily unavailable. Commands fail
    /// fast with zero initial reconnect retries and trigger background reconnection
    /// on subsequent calls.
    pub fn connect_lazy(
        redis_config: &RedisConfig,
        cache_config: CacheConfig,
    ) -> Result<Self, RedisError> {
        let client = build_client(redis_config, &cache_config)?;
        let manager_config = ConnectionManagerConfig::new()
            .set_number_of_retries(0)
            .set_connection_timeout(Some(LAZY_CONNECT_TIMEOUT))
            .set_response_timeout(Some(LAZY_RESPONSE_TIMEOUT));
        let manager = ConnectionManager::new_lazy_with_config(client, manager_config)?;
        Ok(Self {
            manager,
            config: cache_config,
            singleflight: Arc::new(Singleflight::new()),
        })
    }

    /// Returns the active [`CacheConfig`] for this service.
    #[must_use]
    pub fn config(&self) -> &CacheConfig {
        &self.config
    }

    /// Reads and deserializes a JSON-encoded value for `key`, returning `Ok(None)` on a miss.
    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, RedisError> {
        let full_key = self.prefixed_key(key);
        let Some(bytes) = self.get_raw_prefixed(&full_key).await? else {
            return Ok(None);
        };
        let value = serde_json::from_slice(&bytes)?;
        Ok(Some(value))
    }

    /// Serializes `value` as JSON and stores it under `key` with TTL jitter and optional tags.
    pub async fn set_json<T: Serialize + Sync>(
        &self,
        key: &str,
        value: &T,
        options: &CacheOptions,
    ) -> Result<(), RedisError> {
        let bytes = serde_json::to_vec(value)?;
        let full_key = self.prefixed_key(key);
        self.set_raw_prefixed(&full_key, &bytes, options).await
    }

    /// Returns the cached JSON value for `key`, or invokes `loader` once across
    /// concurrent callers on a miss and caches the result.
    pub async fn get_or_load<T, E, F, Fut>(
        &self,
        key: &str,
        options: CacheOptions,
        loader: F,
    ) -> Result<T, E>
    where
        T: Serialize + DeserializeOwned + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<T, E>> + Send,
        E: From<RedisError>,
    {
        self.get_or_load_with_codec(
            key,
            loader,
            move |value| {
                let bytes = serde_json::to_vec(value)?;
                Ok((bytes, options))
            },
            |bytes| Ok(serde_json::from_slice(bytes)?),
        )
        .await
    }

    /// Returns a cached optional value for `key`, caching `None` misses for `miss_ttl`
    /// (negative caching) and coalescing concurrent misses via singleflight.
    pub async fn get_or_load_option<T, E, F, Fut>(
        &self,
        key: &str,
        hit_options: CacheOptions,
        miss_ttl: Duration,
        loader: F,
    ) -> Result<Option<T>, E>
    where
        T: Serialize + DeserializeOwned + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<Option<T>, E>> + Send,
        E: From<RedisError>,
    {
        self.get_or_load_with_codec(
            key,
            loader,
            move |value| match value {
                Some(item) => {
                    let bytes = serde_json::to_vec(&CachedEntry::Hit(item))?;
                    Ok((bytes, hit_options))
                }
                None => {
                    let entry: CachedEntry<&T> = CachedEntry::Miss;
                    let bytes = serde_json::to_vec(&entry)?;
                    let miss_options = CacheOptions::new()
                        .with_ttl(miss_ttl)
                        .with_tags(hit_options.tags);
                    Ok((bytes, miss_options))
                }
            },
            |bytes| {
                let entry = serde_json::from_slice::<CachedEntry<T>>(bytes)?;
                Ok(match entry {
                    CachedEntry::Hit(item) => Some(item),
                    CachedEntry::Miss => None,
                })
            },
        )
        .await
    }

    /// Removes a single cache entry by unprefixed `key`, returning `true` if it existed.
    pub async fn delete(&self, key: &str) -> Result<bool, RedisError> {
        let mut conn = self.manager.clone();
        let full_key = self.prefixed_key(key);
        let removed: usize = redis::cmd("UNLINK")
            .arg(&full_key)
            .query_async(&mut conn)
            .await?;
        Ok(removed > 0)
    }

    /// Removes multiple cache entries by unprefixed keys, returning the number deleted.
    pub async fn delete_many(&self, keys: &[&str]) -> Result<usize, RedisError> {
        if keys.is_empty() {
            return Ok(0);
        }
        let prefixed: Vec<String> = keys.iter().map(|key| self.prefixed_key(key)).collect();
        self.unlink_keys(&prefixed).await
    }

    /// Invalidates all keys matching `prefix` (plus the configured `key_prefix`) using
    /// cursor-based `SCAN` and `UNLINK` batches. Never issues `KEYS`.
    pub async fn invalidate_prefix(&self, prefix: &str) -> Result<usize, RedisError> {
        let mut conn = self.manager.clone();
        let pattern = format!("{}*", self.prefixed_key(prefix));
        let mut cursor: u64 = 0;
        let mut total_deleted = 0;

        loop {
            let (next_cursor, batch): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(SCAN_COUNT)
                .query_async(&mut conn)
                .await?;

            total_deleted += self.unlink_keys(&batch).await?;

            if next_cursor == 0 {
                break;
            }
            cursor = next_cursor;
        }

        Ok(total_deleted)
    }

    /// Invalidates every cache entry associated with `tag` and clears the tag set.
    pub async fn invalidate_tag(&self, tag: &str) -> Result<usize, RedisError> {
        self.invalidate_tags(&[tag]).await
    }

    /// Invalidates every cache entry associated with any of `tags` and clears their tag sets.
    pub async fn invalidate_tags(&self, tags: &[&str]) -> Result<usize, RedisError> {
        if tags.is_empty() {
            return Ok(0);
        }

        let mut conn = self.manager.clone();
        let mut unique_keys = HashSet::new();
        let mut ordered_keys = Vec::new();
        let mut tag_keys = Vec::with_capacity(tags.len());

        for tag in tags {
            if tag.is_empty() {
                continue;
            }
            let tag_key = self.tag_set_key(tag);
            let members: Vec<String> = redis::cmd("SMEMBERS")
                .arg(&tag_key)
                .query_async(&mut conn)
                .await?;

            for member in members {
                if unique_keys.insert(member.clone()) {
                    ordered_keys.push(member);
                }
            }
            tag_keys.push(tag_key);
        }

        let unlinked = self.unlink_keys(&ordered_keys).await?;
        self.unlink_keys(&tag_keys).await?;
        Ok(unlinked)
    }

    pub(crate) fn prefixed_key(&self, key: &str) -> String {
        format!("{}{}", self.config.key_prefix, key)
    }

    pub(crate) async fn get_raw_prefixed(
        &self,
        full_key: &str,
    ) -> Result<Option<Vec<u8>>, RedisError> {
        let mut conn = self.manager.clone();
        let value: Option<Vec<u8>> = redis::cmd("GET")
            .arg(full_key)
            .query_async(&mut conn)
            .await?;
        Ok(value)
    }

    pub(crate) async fn set_raw_prefixed(
        &self,
        full_key: &str,
        bytes: &[u8],
        options: &CacheOptions,
    ) -> Result<(), RedisError> {
        let ttl = self.effective_ttl(options.ttl);
        let ttl_ms = u64::try_from(ttl.as_millis().max(1)).unwrap_or(u64::MAX);
        let mut conn = self.manager.clone();

        redis::cmd("SET")
            .arg(full_key)
            .arg(bytes)
            .arg("PX")
            .arg(ttl_ms)
            .query_async::<()>(&mut conn)
            .await?;

        if options.tags.is_empty() {
            return Ok(());
        }

        let mut seen_tags = HashSet::new();
        for tag in &options.tags {
            if tag.is_empty() || !seen_tags.insert(tag.as_str()) {
                continue;
            }
            let tag_key = self.tag_set_key(tag);
            redis::cmd("SADD")
                .arg(&tag_key)
                .arg(full_key)
                .query_async::<()>(&mut conn)
                .await?;

            let existing_pttl: i64 = redis::cmd("PTTL")
                .arg(&tag_key)
                .query_async(&mut conn)
                .await?;
            let target_pttl = i64::try_from(ttl_ms).unwrap_or(i64::MAX);
            if existing_pttl < target_pttl {
                redis::cmd("PEXPIRE")
                    .arg(&tag_key)
                    .arg(ttl_ms)
                    .query_async::<()>(&mut conn)
                    .await?;
            }
        }

        Ok(())
    }

    fn tag_set_key(&self, tag: &str) -> String {
        format!("{}tag:{}", self.config.key_prefix, tag)
    }

    fn effective_ttl(&self, override_ttl: Option<Duration>) -> Duration {
        let base = override_ttl.unwrap_or(self.config.default_ttl);
        if base.is_zero() || self.config.ttl_jitter_ratio <= 0.0 {
            return base;
        }
        let offset = (fastrand::f64() * 2.0 - 1.0) * self.config.ttl_jitter_ratio;
        let factor = (1.0 + offset).max(0.01);
        base.mul_f64(factor).max(Duration::from_millis(1))
    }

    async fn unlink_keys(&self, full_keys: &[String]) -> Result<usize, RedisError> {
        if full_keys.is_empty() {
            return Ok(0);
        }
        let mut conn = self.manager.clone();
        let mut total = 0;
        for chunk in full_keys.chunks(UNLINK_BATCH_SIZE) {
            let deleted: usize = redis::cmd("UNLINK")
                .arg(chunk)
                .query_async(&mut conn)
                .await?;
            total += deleted;
        }
        Ok(total)
    }

    async fn get_or_load_with_codec<V, E, F, Fut, Enc, Dec>(
        &self,
        key: &str,
        loader: F,
        encode: Enc,
        decode: Dec,
    ) -> Result<V, E>
    where
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<V, E>> + Send,
        Enc: FnOnce(&V) -> Result<(Vec<u8>, CacheOptions), RedisError> + Send,
        Dec: Fn(&[u8]) -> Result<V, RedisError> + Send,
        E: From<RedisError>,
    {
        let full_key = self.prefixed_key(key);

        if let Some(cached) = self.try_read_cached(&full_key, &decode).await? {
            return Ok(cached);
        }

        match self.singleflight.acquire(&full_key).await {
            FlightAcquisition::Waiter(rx) => {
                if let Some(bytes) = Singleflight::wait_for_bytes(rx).await
                    && let Some(value) = self.try_decode_cached(&full_key, &bytes, &decode)?
                {
                    return Ok(value);
                }
                loader().await
            }
            FlightAcquisition::Leader(guard) => {
                let value = match loader().await {
                    Ok(value) => value,
                    Err(err) => {
                        guard.abort().await;
                        return Err(err);
                    }
                };

                let (bytes, options) = match encode(&value) {
                    Ok(encoded) => encoded,
                    Err(err) => {
                        guard.abort().await;
                        return Err(E::from(err));
                    }
                };

                if let Err(err) = self.set_raw_prefixed(&full_key, &bytes, &options).await {
                    match self.config.failure_policy {
                        CacheFailurePolicy::FailClosed => {
                            guard.abort().await;
                            return Err(E::from(err));
                        }
                        CacheFailurePolicy::FailOpen => {
                            tracing::warn!(
                                error = %err,
                                key = %full_key,
                                "redis write failed; failing open"
                            );
                        }
                    }
                }

                guard.complete(bytes).await;
                Ok(value)
            }
        }
    }

    async fn try_read_cached<V, Dec>(
        &self,
        full_key: &str,
        decode: &Dec,
    ) -> Result<Option<V>, RedisError>
    where
        Dec: Fn(&[u8]) -> Result<V, RedisError>,
    {
        match self.get_raw_prefixed(full_key).await {
            Ok(Some(bytes)) => self.try_decode_cached(full_key, &bytes, decode),
            Ok(None) => Ok(None),
            Err(err) => match self.config.failure_policy {
                CacheFailurePolicy::FailClosed => Err(err),
                CacheFailurePolicy::FailOpen => {
                    tracing::warn!(
                        error = %err,
                        key = %full_key,
                        "redis read failed; failing open to loader"
                    );
                    Ok(None)
                }
            },
        }
    }

    fn try_decode_cached<V, Dec>(
        &self,
        full_key: &str,
        bytes: &[u8],
        decode: &Dec,
    ) -> Result<Option<V>, RedisError>
    where
        Dec: Fn(&[u8]) -> Result<V, RedisError>,
    {
        match decode(bytes) {
            Ok(value) => Ok(Some(value)),
            Err(err) => match self.config.failure_policy {
                CacheFailurePolicy::FailClosed => Err(err),
                CacheFailurePolicy::FailOpen => {
                    tracing::warn!(
                        error = %err,
                        key = %full_key,
                        "failed to decode cached entry; failing open to loader"
                    );
                    Ok(None)
                }
            },
        }
    }
}

fn build_client(
    redis_config: &RedisConfig,
    cache_config: &CacheConfig,
) -> Result<Client, RedisError> {
    if redis_config.url.trim().is_empty() {
        return Err(RedisError::InvalidConfig(
            "redis url cannot be empty".to_owned(),
        ));
    }
    cache_config.validate()?;
    Ok(Client::open(redis_config.url.as_str())?)
}
