# dreamwebkit-redis

Redis caching service for DreamWebKit featuring:

- `CacheService`: connection-managed JSON caching with configurable key prefixes, TTL jitter, and fail-open/fail-closed policies.
- Stampede protection (`get_or_load`): in-process singleflight coalescing so concurrent cache misses invoke the loader once and share the result.
- Negative caching (`get_or_load_option`): caches `Option::None` misses with a dedicated short TTL.
- Invalidation: single/bulk `UNLINK`, cursor-based `SCAN` + `UNLINK` prefix invalidation, and Redis Set-backed tag invalidation.
- Optional `axum` feature: `cache_response` middleware layer with `Public`, `VaryHeaders`, and `PerUser` key strategies, `Cache-Control: no-store` bypass, body size caps, and shared tag invalidation.
