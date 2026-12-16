# redis_cache example

Demonstrates two-layer caching with `dreamwebkit::redis`:

1. **HTTP Response Cache (`cache_response`)**: caches `2xx` `GET /products/{id}` responses in Redis and sets `x-cache: HIT | MISS | BYPASS`.
2. **Layer 1 DB Cache (`CacheService::get_or_load_option`)**: coalesces concurrent misses with singleflight so a thundering herd only triggers one simulated database query (`db_queries`).
3. **Invalidation (`PUT /products/{id}`)**: updates the simulated store and clears both the `product:{id}` tag and the HTTP route cache prefix.

## Run

Start Redis via Docker Compose, then run the example:

```bash
./scripts/compose-up.sh
cargo run --example redis_cache --features "redis,axum"
```

Try hitting the endpoints:

```bash
# First read -> x-cache: MISS, db_queries increments to 1
curl -i http://127.0.0.1:3000/products/1

# Subsequent reads -> x-cache: HIT, db_queries stays 1
curl -i http://127.0.0.1:3000/products/1

# Update invalidates cached entries
curl -X PUT http://127.0.0.1:3000/products/1 \
  -H "content-type: application/json" \
  -d '{"name":"Updated Keyboard","price_cents":15900}'

# Inspect total DB query counter
curl http://127.0.0.1:3000/stats
```
