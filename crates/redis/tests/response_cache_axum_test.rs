#![cfg(feature = "axum")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::http::{HeaderName, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use dreamwebkit_redis::axum::{CacheKeyStrategy, ResponseCacheOptions, cache_response};
use dreamwebkit_redis::{CacheConfig, CacheService, RedisConfig};
use tower::ServiceExt;
use uuid::Uuid;

const DEFAULT_REDIS_URL: &str = "redis://:dream_redis_pass@localhost:6379";

fn test_redis_config() -> RedisConfig {
    let url = env::var("REDIS_URL").unwrap_or_else(|_| DEFAULT_REDIS_URL.to_owned());
    RedisConfig::new(url)
}

async fn connect_isolated(name: &str, config: CacheConfig) -> CacheService {
    let prefix = format!("dwk_axum_{name}_{}:", Uuid::new_v4().simple());
    CacheService::connect(&test_redis_config(), config.with_key_prefix(prefix))
        .await
        .expect("connect to redis")
}

async fn response_text(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("read body");
    String::from_utf8(bytes.to_vec()).expect("utf8 body")
}

#[tokio::test]
async fn response_cache_miss_then_hit_and_tag_invalidation() {
    let cache = connect_isolated("basic", CacheConfig::new()).await;
    let hits = Arc::new(AtomicUsize::new(0));

    let app = Router::new()
        .route(
            "/items",
            get(|State(counter): State<Arc<AtomicUsize>>| async move {
                let n = counter.fetch_add(1, Ordering::SeqCst) + 1;
                (
                    [(header::CONTENT_TYPE, "application/json")],
                    format!(r#"{{"call":{n}}}"#),
                )
            }),
        )
        .layer(cache_response(
            cache.clone(),
            ResponseCacheOptions::new()
                .with_ttl(Duration::from_secs(30))
                .with_tag("items"),
        ))
        .with_state(Arc::clone(&hits));

    let resp1 = app
        .clone()
        .oneshot(Request::get("/items").body(Body::empty()).expect("req1"))
        .await
        .expect("resp1");
    assert_eq!(resp1.status(), StatusCode::OK);
    assert_eq!(resp1.headers().get("x-cache").unwrap(), "MISS");
    assert_eq!(
        resp1.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(response_text(resp1).await, r#"{"call":1}"#);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    let resp2 = app
        .clone()
        .oneshot(Request::get("/items").body(Body::empty()).expect("req2"))
        .await
        .expect("resp2");
    assert_eq!(resp2.status(), StatusCode::OK);
    assert_eq!(resp2.headers().get("x-cache").unwrap(), "HIT");
    assert_eq!(
        resp2.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(response_text(resp2).await, r#"{"call":1}"#);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    let cleared = cache.invalidate_tag("items").await.expect("invalidate tag");
    assert_eq!(cleared, 1);

    let resp3 = app
        .oneshot(Request::get("/items").body(Body::empty()).expect("req3"))
        .await
        .expect("resp3");
    assert_eq!(resp3.headers().get("x-cache").unwrap(), "MISS");
    assert_eq!(response_text(resp3).await, r#"{"call":2}"#);
    assert_eq!(hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn non_get_and_no_store_requests_bypass_cache() {
    let cache = connect_isolated("bypass", CacheConfig::new()).await;

    let app = Router::new()
        .route("/items", get(|| async { "ok" }))
        .route("/items", post(|| async { "created" }))
        .route(
            "/private",
            get(|| async { ([(header::CACHE_CONTROL, "no-store")], "secret").into_response() }),
        )
        .layer(cache_response(cache, ResponseCacheOptions::new()));

    let post_resp = app
        .clone()
        .oneshot(Request::post("/items").body(Body::empty()).expect("post"))
        .await
        .expect("post resp");
    assert_eq!(post_resp.headers().get("x-cache").unwrap(), "BYPASS");
    assert_eq!(response_text(post_resp).await, "created");

    let req_no_store = Request::get("/items")
        .header(header::CACHE_CONTROL, "no-cache, no-store")
        .body(Body::empty())
        .expect("req no-store");
    let no_store_resp = app
        .clone()
        .oneshot(req_no_store)
        .await
        .expect("no-store resp");
    assert_eq!(no_store_resp.headers().get("x-cache").unwrap(), "BYPASS");

    let resp_no_store = app
        .clone()
        .oneshot(
            Request::get("/private")
                .body(Body::empty())
                .expect("private"),
        )
        .await
        .expect("private resp");
    assert_eq!(resp_no_store.headers().get("x-cache").unwrap(), "BYPASS");
    assert_eq!(response_text(resp_no_store).await, "secret");
}

#[tokio::test]
async fn per_user_strategy_isolates_users_and_bypasses_missing_header() {
    let cache = connect_isolated("per_user", CacheConfig::new()).await;
    let user_header = HeaderName::from_static("x-user-id");

    let app = Router::new()
        .route(
            "/me",
            get(|req: Request<Body>| async move {
                req.headers()
                    .get("x-user-id")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("anon")
                    .to_owned()
            }),
        )
        .layer(cache_response(
            cache,
            ResponseCacheOptions::new().with_key_strategy(CacheKeyStrategy::PerUser {
                header: user_header,
            }),
        ));

    let missing_resp = app
        .clone()
        .oneshot(Request::get("/me").body(Body::empty()).expect("anon req"))
        .await
        .expect("anon resp");
    assert_eq!(missing_resp.headers().get("x-cache").unwrap(), "BYPASS");
    assert_eq!(response_text(missing_resp).await, "anon");

    let user_a_1 = app
        .clone()
        .oneshot(
            Request::get("/me")
                .header("x-user-id", "alice")
                .body(Body::empty())
                .expect("alice 1"),
        )
        .await
        .expect("alice resp 1");
    assert_eq!(user_a_1.headers().get("x-cache").unwrap(), "MISS");
    assert_eq!(response_text(user_a_1).await, "alice");

    let user_b_1 = app
        .clone()
        .oneshot(
            Request::get("/me")
                .header("x-user-id", "bob")
                .body(Body::empty())
                .expect("bob 1"),
        )
        .await
        .expect("bob resp 1");
    assert_eq!(user_b_1.headers().get("x-cache").unwrap(), "MISS");
    assert_eq!(response_text(user_b_1).await, "bob");

    let user_a_2 = app
        .oneshot(
            Request::get("/me")
                .header("x-user-id", "alice")
                .body(Body::empty())
                .expect("alice 2"),
        )
        .await
        .expect("alice resp 2");
    assert_eq!(user_a_2.headers().get("x-cache").unwrap(), "HIT");
    assert_eq!(response_text(user_a_2).await, "alice");
}

#[tokio::test]
async fn response_exceeding_max_body_bytes_bypasses_cache() {
    let cache = connect_isolated(
        "max_bytes",
        CacheConfig::new().with_max_response_body_bytes(8),
    )
    .await;

    let app = Router::new()
        .route("/large", get(|| async { "0123456789" }))
        .layer(cache_response(cache, ResponseCacheOptions::new()));

    let resp = app
        .clone()
        .oneshot(Request::get("/large").body(Body::empty()).expect("large"))
        .await
        .expect("large resp");
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers().get("x-cache").unwrap(), "BYPASS");
    assert_eq!(response_text(resp).await, "0123456789");

    let resp2 = app
        .oneshot(Request::get("/large").body(Body::empty()).expect("large 2"))
        .await
        .expect("large resp 2");
    assert_eq!(resp2.headers().get("x-cache").unwrap(), "BYPASS");
}

#[tokio::test]
async fn vary_headers_strategy_partitions_cache_by_header() {
    let cache = connect_isolated("vary", CacheConfig::new()).await;

    let app = Router::new()
        .route(
            "/greeting",
            get(|req: Request<Body>| async move {
                match req
                    .headers()
                    .get(header::ACCEPT_LANGUAGE)
                    .and_then(|v| v.to_str().ok())
                {
                    Some("fr") => "bonjour",
                    _ => "hello",
                }
            }),
        )
        .layer(cache_response(
            cache,
            ResponseCacheOptions::new()
                .with_key_strategy(CacheKeyStrategy::VaryHeaders(vec![header::ACCEPT_LANGUAGE])),
        ));

    let en1 = app
        .clone()
        .oneshot(
            Request::get("/greeting")
                .header(header::ACCEPT_LANGUAGE, "en")
                .body(Body::empty())
                .expect("en1"),
        )
        .await
        .expect("en1 resp");
    assert_eq!(en1.headers().get("x-cache").unwrap(), "MISS");
    assert_eq!(response_text(en1).await, "hello");

    let fr1 = app
        .clone()
        .oneshot(
            Request::get("/greeting")
                .header(header::ACCEPT_LANGUAGE, "fr")
                .body(Body::empty())
                .expect("fr1"),
        )
        .await
        .expect("fr1 resp");
    assert_eq!(fr1.headers().get("x-cache").unwrap(), "MISS");
    assert_eq!(response_text(fr1).await, "bonjour");

    let fr2 = app
        .oneshot(
            Request::get("/greeting")
                .header(header::ACCEPT_LANGUAGE, "fr")
                .body(Body::empty())
                .expect("fr2"),
        )
        .await
        .expect("fr2 resp");
    assert_eq!(fr2.headers().get("x-cache").unwrap(), "HIT");
    assert_eq!(response_text(fr2).await, "bonjour");
}
