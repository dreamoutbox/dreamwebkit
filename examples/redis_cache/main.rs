use std::collections::HashMap;
use std::env;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::Result;
use axum::extract::{Path, State};
use axum::response::IntoResponse;
use axum::routing::{get, put};
use axum::{Json, Router};
use dreamwebkit::redis::axum::{ResponseCacheOptions, cache_response};
use dreamwebkit::redis::{CacheConfig, CacheOptions, CacheService, RedisConfig};
use http::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tokio::time::sleep;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    cache: CacheService,
    db: Arc<RwLock<HashMap<u64, Product>>>,
    db_queries: Arc<AtomicUsize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Product {
    id: u64,
    name: String,
    price_cents: u64,
}

#[derive(Deserialize)]
struct UpdateProductRequest {
    name: String,
    price_cents: u64,
}

#[derive(Serialize)]
struct ProductResponse {
    product: Product,
    db_queries: usize,
}

#[derive(Serialize)]
struct StatsResponse {
    db_queries: usize,
}

async fn get_product(State(state): State<AppState>, Path(id): Path<u64>) -> impl IntoResponse {
    let key = format!("product:{id}");
    let tag = format!("product:{id}");
    let options = CacheOptions::new()
        .with_ttl(Duration::from_secs(30))
        .with_tag(tag);

    let db = Arc::clone(&state.db);
    let db_queries = Arc::clone(&state.db_queries);

    let result: Result<Option<Product>, dreamwebkit::redis::RedisError> = state
        .cache
        .get_or_load_option(&key, options, Duration::from_secs(5), || async move {
            let count = db_queries.fetch_add(1, Ordering::SeqCst) + 1;
            tracing::info!(
                product_id = id,
                db_queries = count,
                "simulated Postgres query"
            );
            // Simulate database latency so concurrent misses demonstrate singleflight coalescing.
            sleep(Duration::from_millis(50)).await;
            let guard = db.read().await;
            Ok(guard.get(&id).cloned())
        })
        .await;

    match result {
        Ok(Some(product)) => {
            let db_queries = state.db_queries.load(Ordering::SeqCst);
            (
                StatusCode::OK,
                Json(ProductResponse {
                    product,
                    db_queries,
                }),
            )
                .into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "product not found").into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn update_product(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    Json(payload): Json<UpdateProductRequest>,
) -> impl IntoResponse {
    let updated = Product {
        id,
        name: payload.name,
        price_cents: payload.price_cents,
    };

    state.db.write().await.insert(id, updated.clone());

    // Invalidate Layer 1 DB cache via product tag and Layer 2 HTTP cache for this resource.
    let tag = format!("product:{id}");
    if let Err(err) = state.cache.invalidate_tag(&tag).await {
        tracing::warn!(error = %err, %tag, "failed to invalidate product tag");
    }
    let http_prefix = format!("http:GET:/products/{id}");
    if let Err(err) = state.cache.invalidate_prefix(&http_prefix).await {
        tracing::warn!(error = %err, %http_prefix, "failed to invalidate HTTP route cache");
    }

    let db_queries = state.db_queries.load(Ordering::SeqCst);
    Json(ProductResponse {
        product: updated,
        db_queries,
    })
}

async fn stats(State(state): State<AppState>) -> Json<StatsResponse> {
    Json(StatsResponse {
        db_queries: state.db_queries.load(Ordering::SeqCst),
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let redis_url = env::var("REDIS_URL")
        .unwrap_or_else(|_| "redis://:dream_redis_pass@localhost:6379".to_owned());
    let bind_addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_owned())
        .parse()?;

    let cache = CacheService::connect(
        &RedisConfig::new(redis_url),
        CacheConfig::new()
            .with_key_prefix("example:redis_cache:")
            .with_default_ttl(Duration::from_secs(30)),
    )
    .await?;

    let mut initial_products = HashMap::new();
    initial_products.insert(
        1,
        Product {
            id: 1,
            name: "Mechanical Keyboard".to_owned(),
            price_cents: 14_900,
        },
    );

    let state = AppState {
        cache: cache.clone(),
        db: Arc::new(RwLock::new(initial_products)),
        db_queries: Arc::new(AtomicUsize::new(0)),
    };

    let cached_reads = Router::new()
        .route("/products/{id}", get(get_product))
        .route_layer(cache_response(
            cache,
            ResponseCacheOptions::new()
                .with_ttl(Duration::from_secs(30))
                .with_tag("products_http"),
        ));

    let app = Router::new()
        .merge(cached_reads)
        .route("/products/{id}", put(update_product))
        .route("/stats", get(stats))
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "redis_cache example listening");
    axum::serve(listener, app).await?;
    Ok(())
}
