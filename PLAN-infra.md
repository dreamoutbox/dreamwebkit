# PLAN-infra: cron, kafka, mqtt, storage, redis, docker config

Follows the existing layout: one workspace crate per topic (`crates/<topic>`, package `dreamwebkit-<topic>`), re-exported from the umbrella crate behind a feature. Examples live in `examples/<topic>/`. Verification: `./scripts/lint.sh`, `./scripts/build.sh`, `./scripts/test.sh` (nextest, serial).

## Request summary (deduped, dependency order)
1. Docker foundations: config files in `docker/<service>/`, move cert-setup logic out of compose into `compose-up.sh`, add `compose-reset.sh`.
2. Redis (compose + crate + DB-load-reducing cache design + HTTP response cache + invalidation).
3. Storage (rustfs in compose + opendal S3 presign crate).
4. Cron (`CronJobService` + global `cronjob_register`).
5. Kafka (dev + SASL_SSL SCRAM-SHA-512).
6. MQTT (dev + secure TLS + auth).
7. Examples, docs, CI.

### Phase 1: Docker config layout and scripts [STATUS: TODO]
- Goal: service config under `docker/<service>/`; compose has no setup logic inline.
- Tasks:
  - [ ] Create `docker/postgres/`, `docker/elasticsearch/`, and move `scripts/es-setup-certs.sh` and `scripts/es-secure-healthcheck.sh` into `docker/elasticsearch/`; update mounts
  - [ ] Remove the `elasticsearch-cert-setup` service (compose lines 42-48); `scripts/compose-up.sh` runs cert generation first via a one-shot container invoking the `docker/elasticsearch` script, idempotent when `.certs/` exists; `elasticsearch-secure` no longer `depends_on` it
  - [ ] Add `scripts/compose-reset.sh`: `docker compose down -v --remove-orphans`, optionally wipe `.certs/` (flag `--certs`), then optionally bring up (`--up`); confirm prompt unless `--yes`
  - [ ] Document in README that plain `docker compose up` requires pre-generated certs (or use `./scripts/compose-up.sh`)
  - [ ] Update `.env.example`, README, CI references to moved scripts
- Done when: `./scripts/compose-reset.sh --yes --up` yields healthy Postgres + both ES services; ES tests still pass.

### Phase 2: Redis service and crate `dreamwebkit-redis` [STATUS: TODO]
- Goal: Redis connection plus a two-layer caching design (query cache-aside + Axum response cache) built to shield Postgres from load.
- Tasks:
  - [ ] Compose service `redis` (pinned current `redis` tag, password via env, `docker/redis/redis.conf`), healthcheck script in `docker/redis/`
  - [ ] Crate `crates/redis` using `redis` crate with `ConnectionManager`; `RedisConfig`, `CacheConfig` (key namespace prefix, default TTL, TTL jitter %, max HTTP body bytes, `CacheFailurePolicy` enum: `FailOpen` default / `FailClosed`), `RedisError` (`thiserror`)
  - [ ] **Layer 1 — Data / Query cache-aside (`CacheService`)** for reducing DB load directly:
    - [ ] `get_json`, `set_json` (with TTL, optional jitter, optional tags)
    - [ ] `get_or_load(key, options, loader)` with **in-process singleflight coalescing** (concurrent misses on the same key run the DB loader once and share the result, preventing cache stampedes) and **TTL jitter** (prevents synchronized expiry avalanches)
    - [ ] `get_or_load_option(key, hit_ttl, miss_ttl, loader)` with **negative caching** (caches `None` / not-found briefly using a dedicated sentinel marker so repeated misses for nonexistent IDs do not hammer Postgres)
    - [ ] `CacheFailurePolicy::FailOpen` fallback: on transient Redis errors during reads, log via `tracing::warn!` and fall through to the DB loader instead of failing the request
  - [ ] **Layer 2 — HTTP response cache (`cache_response` Axum layer factory, no caller boilerplate)**:
    - [ ] Caches `GET` `2xx` responses under `max_body_bytes`, sets `x-cache: HIT | MISS | BYPASS`, respects `Cache-Control: no-store`
    - [ ] `CacheKeyStrategy` enum: `Public` (method + path + query), `VaryHeaders(Vec<HeaderName>)`, and `PerUser` (scopes key by user header or request extension key so authenticated responses never leak across users)
    - [ ] Optional tag extractor so cached HTTP responses participate in tag invalidation alongside query-level entries
  - [ ] **Invalidation API**:
    - [ ] `delete(key)` / `delete_many(keys)` for direct post-commit write invalidation
    - [ ] `invalidate_prefix(prefix)` via cursor `SCAN` + `UNLINK` (never `KEYS`)
    - [ ] `invalidate_tag(tag)` / `invalidate_tags(tags)` using Redis Sets (`tag:<name>` -> member keys) + `UNLINK` so mutating one entity clears both its cached DB queries and all dependent HTTP responses
  - [ ] Integration tests (separate files): TTL expiry, singleflight deduplication (N concurrent callers invoke DB loader once), negative caching, fail-open behavior, prefix/tag invalidation, Axum layer hit/miss/bypass/per-user isolation
  - [ ] Umbrella feature `redis`, `scripts` and CI updated; `examples/redis_cache/` showing an Axum API with query-level `get_or_load`, HTTP `cache_response`, DB hit counter proving load reduction, and tag invalidation on write
- Done when: tests pass against compose Redis; example shows concurrent requests triggering 1 DB load, HTTP MISS then HIT, and MISS + reload after write invalidation.

### Phase 3: Storage crate `dreamwebkit-storage` [STATUS: TODO]
- Goal: S3-compatible storage via `opendal` with presigned upload/download URLs.
- Tasks:
  - [ ] Compose service `rustfs` (`rustfs/rustfs:<pinned-tag>` per project Docker rules: ports 9000/9001, `RUSTFS_*` env), `docker/rustfs/` bucket-init script run from `compose-up.sh`
  - [ ] Crate `crates/storage` with `opendal` (`services-s3` feature); `StorageBackend` enum (starting with `S3(S3Config)` including endpoint, region, bucket, credentials, and `path_style` toggle defaulting to `true` for rustfs/S3-compatible endpoints and `false` for AWS S3), `StorageError` (`thiserror`)
  - [ ] `StorageService`: `presign_upload(path, expires_in, content_type)` and `presign_download(path, expires_in)` returning a typed `PresignedRequest` (method, URL, headers); plus `put`, `get`, `delete`, `exists`
  - [ ] Integration tests against compose `rustfs`: presign upload via `reqwest` PUT, download via presigned GET, verify expiry rejection after short TTL, verify `put`/`get`/`exists`/`delete`
  - [ ] Umbrella feature `storage`; `examples/storage_presign/` (Axum endpoints returning presigned upload/download URLs + end-to-end client check in README)
- Done when: tests pass against rustfs; example round-trips a file using presigned URLs.

### Phase 4: Cron crate `dreamwebkit-cron` [STATUS: TODO]
- Goal: `CronJobService::new(...)` plus global `cronjob_register("0 10 * * * *", job)` supporting sync and async jobs.
- Tasks:
  - [ ] Engine: `cron` crate for 6-field (seconds-first) schedule parsing + Tokio scheduler loop (small, deterministic, no heavy runtime deps)
  - [ ] App-owned `CronJobService`:
    - [ ] `CronJobService::new(CronConfig)` (default timezone UTC, overlap policy enum `OverlapPolicy { Skip, Allow }` defaulting to `Skip`)
    - [ ] `cronjob_service.register(expr, job)` accepting `Fn() -> F` where `F: Future<Output = ()> + Send + 'static` (plus `register_sync` or wrapper for sync closures), returning `Result<CronJobHandle, CronError>` (cancelable handle)
    - [ ] `cronjob_service.shutdown().await` for graceful cancellation and draining in-flight runs
    - [ ] Panic isolation via `tokio::spawn` task `JoinHandle` error logging with `tracing::error!` (no `panic::catch_unwind`)
  - [ ] Global convenience API backed by a lazily initialized `OnceLock<CronJobService>`:
    - [ ] `cronjob_init(config)` (optional explicit init before first register; returns error if already initialized)
    - [ ] `cronjob_register(expr, job)` matching the requested signature
    - [ ] `cronjob_shutdown().await`
  - [ ] Tests with `tokio::time::pause` for deterministic firing, invalid expression error, handle cancel, overlap skip, panic isolation, both `CronJobService` and global API
  - [ ] Umbrella feature `cron`; `examples/cron/` showing both `CronJobService::new(...)` and global `cronjob_register(...)`
- Done when: tests pass without real-time sleeps; example fires scheduled async jobs cleanly and shuts down on Ctrl-C.

### Phase 5: Kafka crate `dreamwebkit-kafka` [STATUS: TODO]
- Goal: producer and consumer supporting dev (PLAINTEXT) and secure SASL_SSL (SCRAM-SHA-512).
- Tasks:
  - [ ] Compose: `kafka` (KRaft single node, pinned tag, PLAINTEXT) and `kafka-secure` (KRaft single node, SASL_SSL listener with SCRAM-SHA-512 user bootstrapped); configs, JAAS, and cert generation scripts in `docker/kafka/`, cert generation invoked from `compose-up.sh`
  - [ ] Crate `crates/kafka` on `rdkafka` (`ssl`, `sasl` via vendored/cmake build; document build prerequisites like `cmake`/`pkg-config` in README and CI)
  - [ ] `KafkaConfig` with `KafkaSecurity` enum (`Plaintext`, `SaslSsl { mechanism: SaslMechanism::ScramSha512, username, password, ca_path }`), `KafkaError` (`thiserror`)
  - [ ] `KafkaProducer::send(topic, key, payload)` (+ JSON helper), `KafkaConsumer::subscribe(topics, group_id)` and handler-based `run(handler)` loop with manual commit on success and graceful shutdown
  - [ ] Topic creation admin helper for tests/examples
  - [ ] Integration tests against both `kafka` (dev) and `kafka-secure` (SASL_SSL)
  - [ ] Examples in `examples/kafka/` with three binaries: `server` (Axum POST publishes), `producer`, `consumer` — configurable for dev or secure via env, with README run commands for both
- Done when: produce via Axum server and producer binary, consumer receives both, on both dev and secure brokers.

### Phase 6: MQTT crate `dreamwebkit-mqtt` [STATUS: TODO]
- Goal: publish/subscribe over MQTT supporting dev (plaintext) and secure (TLS + username/password).
- Tasks:
  - [ ] Compose: `mosquitto` (pinned `eclipse-mosquitto` tag, dev plaintext listener on 1883) and `mosquitto-secure` (TLS + password auth listener on 8883); configs, cert generation, and password file generation scripts in `docker/mqtt/` invoked from `compose-up.sh`
  - [ ] Crate `crates/mqtt` on `rumqttc` (with `rustls` TLS support); `MqttConfig` with `MqttSecurity` enum (`Plaintext`, `Tls { ca_path }`), optional `MqttCredentials { username, password }`, `MqttQos` enum, `MqttError` (`thiserror`)
  - [ ] `MqttPublisher::publish(topic, qos, retain, payload)` (+ JSON helper); `MqttSubscriber::run(topics, qos, handler)` with reconnect loop and graceful shutdown
  - [ ] Integration tests (separate files) against both dev (`mosquitto`) and secure (`mosquitto-secure`) brokers
  - [ ] Examples in `examples/mqtt/`: `server` (Axum POST publishes), `producer`, `consumer` — supporting both dev and secure modes via env, with README run commands for both
- Done when: tests pass on both dev and secure brokers; server and producer messages reach the consumer in both modes.

### Phase 7: Umbrella wiring, docs, CI [STATUS: TODO]
- Goal: all new crates consumable via umbrella features and verified in CI.
- Tasks:
  - [ ] Umbrella `Cargo.toml` features `cron`, `kafka`, `mqtt`, `storage`, `redis`; `src/lib.rs` re-exports; `[[example]]` entries
  - [ ] README feature table + per-example READMEs + Docker/cert setup docs; CHANGELOG entry
  - [ ] CI: compose services for new infra, build deps for `rdkafka`, feature matrix
  - [ ] `scripts/package-check.sh` covers all new crates; publish order notes (leaf crates before umbrella)
  - [ ] `.env.example` updated with all new variables
- Done when: `./scripts/lint.sh`, `./scripts/build.sh`, `./scripts/test.sh`, `cargo build --examples --all-features`, and `./scripts/package-check.sh` pass.

## Decisions & remaining risks
- **Cron**: 6-field seconds-first format; provides both app-owned `CronJobService::new(...)` and global `cronjob_register(...)` (backed by lazy `OnceLock`, with optional `cronjob_init(...)` and `cronjob_shutdown()`). Panic isolation uses Tokio task boundaries (no `catch_unwind`).
- **Redis DB-load caching**: two-layer design — query-level `CacheService::get_or_load` (with singleflight stampede protection, TTL jitter, optional negative caching, and fail-open fallback) plus Axum `cache_response` layer (`Public`, `VaryHeaders`, `PerUser` key strategies) sharing tag-based and prefix-based invalidation.
- **Storage**: `opendal` S3 backend with configurable `path_style` (default `true` for local rustfs); verify presign behavior directly against rustfs in Phase 3.
- **Kafka**: `rdkafka` (C/cmake build) for SCRAM-SHA-512 support; increases clean compile time.
- **MQTT**: `eclipse-mosquitto` dev + secure (TLS + username/password) with `rumqttc` (`rustls`).
- **Docker**: cert setup runs in `scripts/compose-up.sh`; plain `docker compose up` requires certs to exist first. Exact image tags for Redis, rustfs, Kafka, and Mosquitto will be pinned at implementation time.
