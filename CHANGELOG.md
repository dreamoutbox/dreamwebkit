# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `dreamwebkit-cron` (`cron` feature): Tokio-based 6-field UTC cron job scheduler with `CronJobService`, process-wide `cronjob_init` / `cronjob_register` / `cronjob_shutdown` registry, `OverlapPolicy::Skip` / `Allow`, task-boundary panic isolation, and graceful shutdown.
- `dreamwebkit-redis` (`redis` feature, optional `axum` feature): `CacheService` with key prefixes, TTL jitter, fail-open/fail-closed policies, in-process singleflight stampede protection (`get_or_load`), negative caching (`get_or_load_option`), `SCAN` + `UNLINK` prefix and Redis Set-backed tag invalidation, and `cache_response` Axum middleware (`Public`, `VaryHeaders`, `PerUser`).
- `dreamwebkit-storage` (`storage` feature): S3-compatible `StorageService` (`put`, `get`, `delete`, `exists`, `presign_upload`, `presign_download`) and `PresignedRequest` built on Apache OpenDAL (`opendal`) targeting AWS S3 and RustFS.
- `dreamwebkit-kafka` (`kafka` feature): `KafkaAdmin`, `KafkaProducer`, and `KafkaConsumer` built on `rdkafka` supporting `PLAINTEXT` and `SASL_SSL` (`SCRAM-SHA-512`) with custom CA verification and manual post-handler sync commits.
- `dreamwebkit-mqtt` (`mqtt` feature): `MqttPublisher` and `MqttSubscriber` built on `rumqttc` supporting plaintext and TLS (`rustls`) + username/password authentication with automatic resubscription on reconnect.
- New runnable examples under `examples/cron/`, `examples/redis_cache/`, `examples/storage_presign/`, `examples/kafka/` (`kafka_server`, `kafka_producer`, `kafka_consumer`), and `examples/mqtt/` (`mqtt_server`, `mqtt_producer`, `mqtt_consumer`).
- Expanded Docker Compose stack and `docker/<service>/` helper configs/scripts for Redis 8, RustFS 1.0.7 (with SigV4 bucket initialization in `docker/rustfs/init-bucket.sh`), Apache Kafka 3.9.0 (dev `PLAINTEXT` + `SASL_SSL`), and Eclipse Mosquitto 2.0.21 (dev + TLS/auth), plus `./scripts/compose-reset.sh`.

## [0.1.0] - 2026-12-16

### Added
- Workspace layout with standalone crates (`dreamwebkit-migrate`, `dreamwebkit-email`, `dreamwebkit-user`, `dreamwebkit-stripe`, `dreamwebkit-search`) and feature-gated umbrella crate `dreamwebkit`.
- `dreamwebkit-migrate`: embedded PostgreSQL migration runner with per-module tracking tables, advisory locks, SHA-256 checksum validation, and `pending` checks.
- `dreamwebkit-email`: pluggable `EmailSender` trait, `EmailMessage`, `MockEmailSender`, and optional `SmtpEmailSender` via `lettre` (`smtp` feature).
- `dreamwebkit-user`: `User` (`BIGINT` identity PK + `UUID`), Argon2id hashing, email normalization/validation, `UserService` (`register`, `authenticate`, `login` via `LoginIdentifier`, lookups), HS256 JWT signing/verification + Axum middleware/extractor, cookie sessions + logout, and single-use password reset.
- `dreamwebkit-stripe`: one-time Checkout sessions, full/partial refunds with idempotency keys, constant-time HMAC-SHA256 webhook verification and async `on_event` dispatcher with Axum handler, and feature-gated `subscription` submodule with Postgres migration and webhook sync.
- `dreamwebkit-search`: Elasticsearch 9 client (`elasticsearch` crate + `reqwest` fallback) supporting unauthenticated dev clusters and TLS + Basic/API-key auth, index/alias management, document CRUD, bulk indexing, `search_after` pagination, terms aggregations, completion suggest, and zero-downtime reindex helper.
- Ten per-topic runnable examples under `examples/<topic>/` and Docker Compose stack (Postgres 18, Adminer, dev ES 9, TLS-secured ES 9).
