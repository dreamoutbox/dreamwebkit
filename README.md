# dreamwebkit

Reusable Rust web building blocks for **Axum** and **PostgreSQL**: user authentication (JWT, cookie sessions, password reset), Stripe payments/webhooks/subscriptions, embedded database migrations, Elasticsearch 9 search, UTC cron scheduling, Redis caching, S3-compatible object storage, Kafka streaming, and MQTT messaging.

## Workspace layout

Every topic lives in its own crate under `crates/<topic>` and is also re-exported through the umbrella `dreamwebkit` crate behind feature flags:

| Crate | Path | Umbrella module | Purpose |
| --- | --- | --- | --- |
| `dreamwebkit` | `.` | root | Feature-gated facade + `migrate_all` / `pending_all` |
| `dreamwebkit-migrate` | `crates/migrate` | `dreamwebkit::migrate` | Embedded PostgreSQL migration runner with per-module tracking tables |
| `dreamwebkit-email` | `crates/email` | `dreamwebkit::email` | Pluggable `EmailSender`, `MockEmailSender`, and optional `SmtpEmailSender` (`lettre`) |
| `dreamwebkit-user` | `crates/user` | `dreamwebkit::user` | Users (`BIGINT` PK + `UUID`), Argon2id, `authenticate`/`login`, JWT, sessions, password reset |
| `dreamwebkit-stripe` | `crates/stripe` | `dreamwebkit::stripe` | Checkout sessions, refunds, HMAC webhook verification/dispatch, optional `subscription` submodule |
| `dreamwebkit-search` | `crates/search` | `dreamwebkit::search` | Elasticsearch 9 client (dev + TLS/Basic/API-key) with `reqwest` fallback |
| `dreamwebkit-cron` | `crates/cron` | `dreamwebkit::cron` | Tokio 6-field UTC cron job scheduler (`CronJobService` + `cronjob_register`) with overlap protection and panic isolation |
| `dreamwebkit-redis` | `crates/redis` | `dreamwebkit::redis` | Redis `CacheService` with singleflight stampede protection, negative caching, tag/prefix invalidation, and Axum response cache middleware |
| `dreamwebkit-storage` | `crates/storage` | `dreamwebkit::storage` | S3-compatible `StorageService` and presigned upload/download URL generation via OpenDAL (AWS S3 / RustFS) |
| `dreamwebkit-kafka` | `crates/kafka` | `dreamwebkit::kafka` | Kafka `KafkaProducer`, `KafkaConsumer`, and `KafkaAdmin` supporting `PLAINTEXT` and `SASL_SSL` (`SCRAM-SHA-512`) |
| `dreamwebkit-mqtt` | `crates/mqtt` | `dreamwebkit::mqtt` | MQTT `MqttPublisher` and `MqttSubscriber` (`rumqttc`) supporting plaintext and TLS + username/password auth |

## System prerequisites

The `kafka` feature (`dreamwebkit-kafka` via `rdkafka` `cmake-build`) compiles `librdkafka` from source and requires native build tools and TLS/SASL development headers on Linux:

```sh
sudo apt-get update
sudo apt-get install -y cmake pkg-config libssl-dev libsasl2-dev
```

## Installation

### Via crates.io (umbrella crate)

```toml
[dependencies]
dreamwebkit = { version = "0.1", features = ["user", "stripe", "subscription", "search", "cron", "redis", "storage", "kafka", "mqtt"] }
```

Or depend on individual workspace crates:

```toml
[dependencies]
dreamwebkit-user = "0.1"
dreamwebkit-stripe = { version = "0.1", features = ["subscription"] }
dreamwebkit-search = "0.1"
dreamwebkit-cron = "0.1"
dreamwebkit-redis = { version = "0.1", features = ["axum"] }
dreamwebkit-storage = "0.1"
dreamwebkit-kafka = "0.1"
dreamwebkit-mqtt = "0.1"
```

### Via GitHub

```toml
[dependencies]
dreamwebkit = { git = "https://github.com/dreamoutbox/dreamwebkit", tag = "v0.1.0", features = ["user", "stripe", "search", "redis", "storage"] }
```

Individual crates also work directly from the same git repository:

```toml
[dependencies]
dreamwebkit-user = { git = "https://github.com/dreamoutbox/dreamwebkit", tag = "v0.1.0" }
```

## Feature flags (`dreamwebkit`)

| Feature | Default | Implies | Description |
| --- | --- | --- | --- |
| `axum` | yes | `dreamwebkit-user?/axum`, `dreamwebkit-stripe?/axum`, `dreamwebkit-redis?/axum` | Axum extractors, middleware, response cache, and webhook handler |
| `postgres` | no | `dreamwebkit-migrate`, `sqlx` | Top-level `migrate_all` / `pending_all` runner |
| `email` | no | `dreamwebkit-email` | `EmailSender` trait, `EmailMessage`, `MockEmailSender` |
| `smtp` | no | `email`, `dreamwebkit-email/smtp` | `SmtpEmailSender` via `lettre` (rustls) |
| `user` | no | `postgres`, `email`, `dreamwebkit-user` | User service, JWT, sessions, password reset |
| `stripe` | no | `dreamwebkit-stripe` | Checkout sessions, refunds, webhook verifier & dispatcher |
| `subscription` | no | `stripe`, `postgres`, `dreamwebkit-stripe/subscription` | Stripe Billing subscriptions API, Postgres table & webhook sync |
| `search` | no | `dreamwebkit-search` | Elasticsearch 9 client, indexing, search, aggregations, suggest, reindex |
| `cron` | no | `dreamwebkit-cron` | Tokio 6-field UTC cron job scheduler and global registry |
| `redis` | no | `dreamwebkit-redis` | Redis `CacheService`, singleflight, tag/prefix invalidation, Axum cache middleware (with `axum`) |
| `storage` | no | `dreamwebkit-storage` | OpenDAL S3-compatible object storage and presigned upload/download URLs |
| `kafka` | no | `dreamwebkit-kafka` | `KafkaProducer`, `KafkaConsumer`, and `KafkaAdmin` (`PLAINTEXT` and `SASL_SSL`) |
| `mqtt` | no | `dreamwebkit-mqtt` | `MqttPublisher` and `MqttSubscriber` (plaintext and TLS) |

Disable default features (`default-features = false`) when using `dreamwebkit` without Axum.

## Database schema & migrations

Every table uses an integer identity primary key (`BIGINT GENERATED ALWAYS AS IDENTITY`). The `users` table also provides a unique `uuid` column for external exposure. Host applications extend user data by adding their own tables with a foreign key `REFERENCES users(id)`.

Invoke migrations from application startup code (similar to GORM `AutoMigrate`):

```rust,no_run
use dreamwebkit::{MigrationModule, migrate_all};
use sqlx::PgPool;

async fn init_db(pool: &PgPool) -> Result<(), dreamwebkit::migrate::MigrateError> {
    migrate_all(pool, &[MigrationModule::User, MigrationModule::Subscription]).await?;
    Ok(())
}
```

Each module tracks applied versions in its own table (`_dreamwebkit_user_migrations`, `_dreamwebkit_subscription_migrations`) so it never collides with your application's `_sqlx_migrations`.

## Examples

Runnable per-topic examples live under `examples/<topic>/`:

- `examples/migrate/` — `pending_all` and `migrate_all`
- `examples/extend_user/` — consumer table with foreign key to `users(id)`
- `examples/user_jwt/` — Axum register/login/JWT middleware + `AuthUser`
- `examples/user_session/` — Axum cookie sessions + logout
- `examples/password_reset/` — forgot/reset password with `MockEmailSender` or `SmtpEmailSender`
- `examples/stripe_checkout/` — one-time Checkout Session and partial Refund
- `examples/stripe_webhook/` — Axum `POST /webhooks/stripe` with HMAC signature verification
- `examples/stripe_subscription/` — Stripe Billing subscriptions + Postgres sync
- `examples/search_basic/` — dev Elasticsearch indexing, search, aggregations, and autocomplete
- `examples/search_secure/` — TLS + Basic Auth Elasticsearch with custom CA certificate
- `examples/cron/` — global `cronjob_register` and app-owned `CronJobService` with graceful shutdown
- `examples/redis_cache/` — Axum product endpoint demonstrating singleflight DB caching + HTTP response caching and invalidation
- `examples/storage_presign/` — Axum endpoints issuing presigned RustFS/S3 PUT upload and GET download URLs
- `examples/kafka/` — `kafka_server` (Axum HTTP-to-Kafka producer), `kafka_producer` CLI, and `kafka_consumer` CLI (`PLAINTEXT` and `SASL_SSL`)
- `examples/mqtt/` — `mqtt_server` (Axum HTTP-to-MQTT publisher), `mqtt_producer` CLI, and `mqtt_consumer` CLI (plaintext and TLS)

See each folder's `README.md` for required environment variables and run commands.

## Local development

Service configs and container helper scripts live under `docker/<service>/` (`postgres`, `elasticsearch`, `redis`, `rustfs`, `kafka`, `mqtt`). Plain `docker compose up` expects generated TLS certificates and Mosquitto password files under `.certs/` (and a RustFS bucket initialized via `docker/rustfs/init-bucket.sh`); use `./scripts/compose-up.sh` to generate any missing credentials/certificates and start the full stack.

```sh
./scripts/compose-up.sh                 # generates missing certs/auth, starts all services, initializes RustFS bucket
./scripts/build.sh                      # checks all workspace crates and feature combinations
./scripts/lint.sh                       # cargo fmt --check + clippy -D warnings
./scripts/test.sh                       # cargo nextest (serial, fail-fast) + doctests
./scripts/package-check.sh              # rustdoc check, package file list check, publish dry-run
./scripts/compose-down.sh               # stops local containers
./scripts/compose-reset.sh --yes --certs --up  # tears down containers/volumes, wipes .certs/, and brings services back up
```

## Versioning and publishing

1. Bump `[workspace.package].version` and internal `[workspace.dependencies]` versions together in `Cargo.toml`.
2. Update `CHANGELOG.md` and commit the release prep.
3. Verify packaging with `./scripts/package-check.sh`.
4. Tag the release (`git tag v0.1.0`) and publish in dependency order:
   1. `cargo publish -p dreamwebkit-migrate`
   2. `cargo publish -p dreamwebkit-email`
   3. `cargo publish -p dreamwebkit-user`
   4. `cargo publish -p dreamwebkit-stripe`
   5. `cargo publish -p dreamwebkit-search`
   6. `cargo publish -p dreamwebkit-cron`
   7. `cargo publish -p dreamwebkit-redis`
   8. `cargo publish -p dreamwebkit-storage`
   9. `cargo publish -p dreamwebkit-kafka`
   10. `cargo publish -p dreamwebkit-mqtt`
   11. `cargo publish -p dreamwebkit`
   (Or run `cargo publish --workspace` on Cargo 1.90+.)

## License

MIT — see [LICENSE](LICENSE).
