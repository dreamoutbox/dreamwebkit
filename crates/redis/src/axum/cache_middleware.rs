use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::body::{Body, HttpBody};
use axum::extract::{Request, State};
use axum::middleware::{self, FromFnLayer, Next};
use axum::response::Response;
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};

use crate::axum::cached_http_response::CachedHttpResponse;
use crate::axum::{CacheKeyStrategy, ResponseCacheOptions};
use crate::{CacheFailurePolicy, CacheOptions, CacheService};

type CacheMiddlewareState = Arc<(CacheService, ResponseCacheOptions)>;
type CacheMiddlewareFuture = Pin<Box<dyn Future<Output = Response> + Send>>;
type CacheMiddlewareFn = fn(State<CacheMiddlewareState>, Request, Next) -> CacheMiddlewareFuture;

const X_CACHE_HEADER: HeaderName = HeaderName::from_static("x-cache");
const CACHE_STATUS_MISS: HeaderValue = HeaderValue::from_static("MISS");
const CACHE_STATUS_BYPASS: HeaderValue = HeaderValue::from_static("BYPASS");

/// Returns an Axum middleware layer that caches `2xx` `GET` responses in Redis.
///
/// Apply directly with `.layer(cache_response(cache, options))` or
/// `.route_layer(cache_response(cache, options))`.
///
/// Sets the `x-cache` response header to `HIT`, `MISS`, or `BYPASS`.
pub fn cache_response(
    cache: CacheService,
    options: ResponseCacheOptions,
) -> FromFnLayer<CacheMiddlewareFn, CacheMiddlewareState, (State<CacheMiddlewareState>, Request)> {
    let state = Arc::new((cache, options));
    middleware::from_fn_with_state(state, run_response_cache as CacheMiddlewareFn)
}

fn run_response_cache(
    State(state): State<CacheMiddlewareState>,
    request: Request,
    next: Next,
) -> CacheMiddlewareFuture {
    Box::pin(async move {
        let (cache, options) = state.as_ref();

        if request.method() != Method::GET || has_no_store(request.headers()) {
            return bypass_next(request, next).await;
        }

        let Some(relative_key) = build_cache_key(&request, &options.key_strategy) else {
            return bypass_next(request, next).await;
        };
        let full_key = cache.prefixed_key(&relative_key);

        match cache.get_raw_prefixed(&full_key).await {
            Ok(Some(bytes)) => match CachedHttpResponse::decode(&bytes)
                .and_then(CachedHttpResponse::into_response)
            {
                Ok(response) => return response,
                Err(err) => {
                    if let Some(fail_response) = handle_cache_failure(
                        cache.config().failure_policy,
                        &err,
                        &full_key,
                        "decode cached HTTP response",
                    ) {
                        return fail_response;
                    }
                }
            },
            Ok(None) => {}
            Err(err) => {
                if let Some(fail_response) = handle_cache_failure(
                    cache.config().failure_policy,
                    &err,
                    &full_key,
                    "read cached HTTP response",
                ) {
                    return fail_response;
                }
                return bypass_next(request, next).await;
            }
        }

        let mut response = next.run(request).await;
        if !response.status().is_success() || has_no_store(response.headers()) {
            set_cache_status(&mut response, CACHE_STATUS_BYPASS);
            return response;
        }

        let max_bytes = cache.config().max_response_body_bytes;
        let max_bytes_u64 = u64::try_from(max_bytes).unwrap_or(u64::MAX);
        if exceeds_content_length(response.headers(), max_bytes)
            || response.body().size_hint().lower() > max_bytes_u64
        {
            set_cache_status(&mut response, CACHE_STATUS_BYPASS);
            return response;
        }

        let (parts, body) = response.into_parts();
        let bytes = match axum::body::to_bytes(body, max_bytes.saturating_add(1)).await {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::warn!(
                    error = %err,
                    key = %full_key,
                    "failed to buffer HTTP response body for caching"
                );
                return error_response(StatusCode::BAD_GATEWAY, "response buffering failed");
            }
        };

        if bytes.len() > max_bytes {
            let mut rebuilt = Response::from_parts(parts, Body::from(bytes));
            set_cache_status(&mut rebuilt, CACHE_STATUS_BYPASS);
            return rebuilt;
        }

        let cached_entry = CachedHttpResponse::from_parts(&parts, bytes.to_vec());
        let encoded = match cached_entry.encode() {
            Ok(encoded) => encoded,
            Err(err) => {
                tracing::warn!(error = %err, key = %full_key, "failed to encode HTTP response");
                let mut rebuilt = Response::from_parts(parts, Body::from(bytes));
                set_cache_status(&mut rebuilt, CACHE_STATUS_BYPASS);
                return rebuilt;
            }
        };

        let mut store_options = CacheOptions::new().with_tags(options.tags.iter().cloned());
        if let Some(ttl) = options.ttl {
            store_options = store_options.with_ttl(ttl);
        }

        let mut rebuilt = Response::from_parts(parts, Body::from(bytes));
        match cache
            .set_raw_prefixed(&full_key, &encoded, &store_options)
            .await
        {
            Ok(()) => set_cache_status(&mut rebuilt, CACHE_STATUS_MISS),
            Err(err) => {
                if let Some(fail_response) = handle_cache_failure(
                    cache.config().failure_policy,
                    &err,
                    &full_key,
                    "store cached HTTP response",
                ) {
                    return fail_response;
                }
                set_cache_status(&mut rebuilt, CACHE_STATUS_BYPASS);
            }
        }

        rebuilt
    })
}

async fn bypass_next(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    set_cache_status(&mut response, CACHE_STATUS_BYPASS);
    response
}

fn set_cache_status(response: &mut Response, status: HeaderValue) {
    response.headers_mut().insert(X_CACHE_HEADER, status);
}

fn has_no_store(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::CACHE_CONTROL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|directive| directive.trim().eq_ignore_ascii_case("no-store"))
}

fn exceeds_content_length(headers: &HeaderMap, max_bytes: usize) -> bool {
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .is_some_and(|len| len > max_bytes)
}

fn build_cache_key(request: &Request, strategy: &CacheKeyStrategy) -> Option<String> {
    let path_and_query = request
        .uri()
        .path_and_query()
        .map_or_else(|| request.uri().path(), |pq| pq.as_str());
    let mut key = format!("http:GET:{path_and_query}");

    match strategy {
        CacheKeyStrategy::Public => Some(key),
        CacheKeyStrategy::VaryHeaders(header_names) => {
            for name in header_names {
                key.push('|');
                key.push_str(name.as_str());
                key.push('=');
                let mut first = true;
                for value in request.headers().get_all(name) {
                    if !first {
                        key.push(',');
                    }
                    first = false;
                    key.push_str(&String::from_utf8_lossy(value.as_bytes()));
                }
            }
            Some(key)
        }
        CacheKeyStrategy::PerUser { header } => {
            let value = request.headers().get(header)?.to_str().ok()?.trim();
            if value.is_empty() {
                return None;
            }
            key.push_str("|user:");
            key.push_str(header.as_str());
            key.push('=');
            key.push_str(value);
            Some(key)
        }
    }
}

fn handle_cache_failure(
    policy: CacheFailurePolicy,
    err: &crate::RedisError,
    full_key: &str,
    action: &str,
) -> Option<Response> {
    match policy {
        CacheFailurePolicy::FailClosed => {
            tracing::error!(error = %err, key = %full_key, "redis failure during {action}");
            Some(error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "cache backend unavailable",
            ))
        }
        CacheFailurePolicy::FailOpen => {
            tracing::warn!(error = %err, key = %full_key, "redis failure during {action}; failing open");
            None
        }
    }
}

fn error_response(status: StatusCode, message: &'static str) -> Response {
    let mut response = Response::new(Body::from(message));
    *response.status_mut() = status;
    response
}
