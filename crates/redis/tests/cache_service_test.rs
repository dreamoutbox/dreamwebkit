#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use dreamwebkit_redis::{
    CacheConfig, CacheFailurePolicy, CacheOptions, CacheService, RedisConfig, RedisError,
};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;
use uuid::Uuid;

const DEFAULT_REDIS_URL: &str = "redis://:dream_redis_pass@localhost:6379";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Product {
    id: u64,
    name: String,
}

fn test_redis_config() -> RedisConfig {
    let url = env::var("REDIS_URL").unwrap_or_else(|_| DEFAULT_REDIS_URL.to_owned());
    RedisConfig::new(url)
}

fn unique_prefix(name: &str) -> String {
    format!("dwk_test_{name}_{}:", Uuid::new_v4().simple())
}

async fn connect_isolated(name: &str, config: CacheConfig) -> CacheService {
    let config = config.with_key_prefix(unique_prefix(name));
    CacheService::connect(&test_redis_config(), config)
        .await
        .expect("connect to redis")
}

fn unused_redis_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("read local addr").port();
    drop(listener);
    format!("redis://127.0.0.1:{port}")
}

#[tokio::test]
async fn set_and_get_json_respects_ttl_expiry() {
    let cache = connect_isolated("ttl", CacheConfig::new().with_ttl_jitter_ratio(0.0)).await;

    let product = Product {
        id: 7,
        name: "Widget".to_owned(),
    };
    cache
        .set_json(
            "product:7",
            &product,
            &CacheOptions::new().with_ttl(Duration::from_millis(120)),
        )
        .await
        .expect("set json");

    let hit: Option<Product> = cache.get_json("product:7").await.expect("get json hit");
    assert_eq!(hit, Some(product));

    sleep(Duration::from_millis(220)).await;

    let expired: Option<Product> = cache.get_json("product:7").await.expect("get json expired");
    assert_eq!(expired, None);
}

#[tokio::test]
async fn get_or_load_coalesces_concurrent_misses_via_singleflight() {
    let cache = connect_isolated("singleflight", CacheConfig::new()).await;
    let calls = Arc::new(AtomicUsize::new(0));

    let mut handles = Vec::with_capacity(10);
    for _ in 0..10 {
        let cache = cache.clone();
        let calls = Arc::clone(&calls);
        handles.push(tokio::spawn(async move {
            cache
                .get_or_load("hot:1", CacheOptions::new(), || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    sleep(Duration::from_millis(60)).await;
                    Ok::<Product, RedisError>(Product {
                        id: 1,
                        name: "Coalesced".to_owned(),
                    })
                })
                .await
        }));
    }

    for handle in handles {
        let product = handle
            .await
            .expect("task join")
            .expect("get_or_load succeeds");
        assert_eq!(product.id, 1);
        assert_eq!(product.name, "Coalesced");
    }

    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn get_or_load_option_negatively_caches_none() {
    let cache = connect_isolated("neg_cache", CacheConfig::new().with_ttl_jitter_ratio(0.0)).await;
    let calls = Arc::new(AtomicUsize::new(0));

    let first = cache
        .get_or_load_option(
            "missing:42",
            CacheOptions::new().with_ttl(Duration::from_secs(30)),
            Duration::from_millis(150),
            || {
                let calls = Arc::clone(&calls);
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok::<Option<Product>, RedisError>(None)
                }
            },
        )
        .await
        .expect("first lookup");
    assert_eq!(first, None);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let second = cache
        .get_or_load_option(
            "missing:42",
            CacheOptions::new().with_ttl(Duration::from_secs(30)),
            Duration::from_millis(150),
            || {
                let calls = Arc::clone(&calls);
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok::<Option<Product>, RedisError>(Some(Product {
                        id: 42,
                        name: "ShouldNotLoadYet".to_owned(),
                    }))
                }
            },
        )
        .await
        .expect("negative cache hit");
    assert_eq!(second, None);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    sleep(Duration::from_millis(240)).await;

    let third = cache
        .get_or_load_option(
            "missing:42",
            CacheOptions::new().with_ttl(Duration::from_secs(30)),
            Duration::from_millis(150),
            || {
                let calls = Arc::clone(&calls);
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok::<Option<Product>, RedisError>(Some(Product {
                        id: 42,
                        name: "Created".to_owned(),
                    }))
                }
            },
        )
        .await
        .expect("reload after negative ttl expiry");
    assert_eq!(
        third,
        Some(Product {
            id: 42,
            name: "Created".to_owned(),
        })
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn invalidate_prefix_removes_only_matching_keys() {
    let cache = connect_isolated("prefix", CacheConfig::new()).await;

    cache
        .set_json("users:1", &1_u64, &CacheOptions::new())
        .await
        .expect("set users:1");
    cache
        .set_json("users:2", &2_u64, &CacheOptions::new())
        .await
        .expect("set users:2");
    cache
        .set_json("orders:1", &99_u64, &CacheOptions::new())
        .await
        .expect("set orders:1");

    let deleted = cache
        .invalidate_prefix("users:")
        .await
        .expect("invalidate prefix");
    assert_eq!(deleted, 2);

    assert_eq!(
        cache.get_json::<u64>("users:1").await.expect("get users:1"),
        None
    );
    assert_eq!(
        cache.get_json::<u64>("users:2").await.expect("get users:2"),
        None
    );
    assert_eq!(
        cache
            .get_json::<u64>("orders:1")
            .await
            .expect("get orders:1"),
        Some(99)
    );
}

#[tokio::test]
async fn invalidate_tag_removes_tagged_entries_across_prefixes() {
    let cache = connect_isolated("tags", CacheConfig::new()).await;

    let shared_tag_opts = CacheOptions::new().with_tag("product:55");
    cache
        .set_json("db:product:55", &"db_val", &shared_tag_opts)
        .await
        .expect("set db entry");
    cache
        .set_json("view:product:55", &"view_val", &shared_tag_opts)
        .await
        .expect("set view entry");
    cache
        .set_json(
            "db:product:99",
            &"other_val",
            &CacheOptions::new().with_tag("product:99"),
        )
        .await
        .expect("set unrelated entry");

    let invalidated = cache
        .invalidate_tag("product:55")
        .await
        .expect("invalidate tag");
    assert_eq!(invalidated, 2);

    assert_eq!(
        cache
            .get_json::<String>("db:product:55")
            .await
            .expect("get db:product:55"),
        None
    );
    assert_eq!(
        cache
            .get_json::<String>("view:product:55")
            .await
            .expect("get view:product:55"),
        None
    );
    assert_eq!(
        cache
            .get_json::<String>("db:product:99")
            .await
            .expect("get db:product:99"),
        Some("other_val".to_owned())
    );
}

#[tokio::test]
async fn delete_and_delete_many_remove_entries() {
    let cache = connect_isolated("delete", CacheConfig::new()).await;

    cache
        .set_json("k1", &1_u64, &CacheOptions::new())
        .await
        .expect("set k1");
    cache
        .set_json("k2", &2_u64, &CacheOptions::new())
        .await
        .expect("set k2");
    cache
        .set_json("k3", &3_u64, &CacheOptions::new())
        .await
        .expect("set k3");

    assert!(cache.delete("k1").await.expect("delete k1"));
    assert!(!cache.delete("k1").await.expect("delete missing k1"));

    let removed = cache
        .delete_many(&["k2", "k3", "missing"])
        .await
        .expect("delete many");
    assert_eq!(removed, 2);
}

#[tokio::test]
async fn failure_policy_fail_open_vs_fail_closed() {
    let down_url = unused_redis_url();
    let redis_cfg = RedisConfig::new(down_url);

    let fail_open = CacheService::connect_lazy(
        &redis_cfg,
        CacheConfig::new()
            .with_key_prefix(unique_prefix("fail_open"))
            .with_failure_policy(CacheFailurePolicy::FailOpen),
    )
    .expect("build lazy fail-open cache");

    let value = fail_open
        .get_or_load("item:1", CacheOptions::new(), || async {
            Ok::<String, RedisError>("from_db".to_owned())
        })
        .await
        .expect("fail-open should fall back to loader");
    assert_eq!(value, "from_db");

    let fail_closed = CacheService::connect_lazy(
        &redis_cfg,
        CacheConfig::new()
            .with_key_prefix(unique_prefix("fail_closed"))
            .with_failure_policy(CacheFailurePolicy::FailClosed),
    )
    .expect("build lazy fail-closed cache");

    let calls = Arc::new(AtomicUsize::new(0));
    let err = fail_closed
        .get_or_load("item:1", CacheOptions::new(), || {
            let calls = Arc::clone(&calls);
            async move {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok::<String, RedisError>("should_not_run".to_owned())
            }
        })
        .await
        .expect_err("fail-closed must propagate redis error");
    assert!(matches!(err, RedisError::Connection(_)));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}
