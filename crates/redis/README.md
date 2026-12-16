# dreamwebkit-redis

Redis caching service for DreamWebKit featuring:

- `CacheService`: connection-managed JSON caching with configurable key prefixes, TTL jitter, and fail-open/fail-closed policies.
- Stampede protection (`get_or_load`): in-process singleflight coalescing so concurrent cache misses invoke the loader once and share the result.
- Negative caching (`get_or_load_option`): caches `Option::None` misses with a dedicated short TTL.
- Invalidation: single/bulk `UNLINK`, cursor-based `SCAN` + `UNLINK` prefix invalidation, and Redis Set-backed tag invalidation.
- Optional `axum` feature: `cache_response` middleware layer with `Public`, `VaryHeaders`, and `PerUser` key strategies, `Cache-Control: no-store` bypass, body size caps, and shared tag invalidation.

## Quick Example

```rust,no_run
use std::time::Duration;

use dreamwebkit_redis::{CacheConfig, CacheOptions, CacheService, RedisConfig};

# async fn run() -> Result<(), dreamwebkit_redis::RedisError> {
let cache = CacheService::connect(
    &RedisConfig::new("redis://:dream_redis_pass@localhost:6379"),
    CacheConfig::new().with_key_prefix("app:"),
)
.await?;

let value: String = cache
    .get_or_load(
        "greeting",
        CacheOptions::new().with_ttl(Duration::from_secs(60)).with_tag("greetings"),
        || async { Ok("hello redis".to_owned()) },
    )
    .await?;

println!("{value}");
# Ok(())
# }
```
