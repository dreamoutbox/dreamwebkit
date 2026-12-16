//! Reusable Rust web building blocks for Axum and PostgreSQL.
//!
//! Each topic is available either as a standalone workspace crate (`dreamwebkit-migrate`,
//! `dreamwebkit-email`, `dreamwebkit-user`, `dreamwebkit-stripe`, `dreamwebkit-search`,
//! `dreamwebkit-cron`, `dreamwebkit-redis`, `dreamwebkit-storage`, `dreamwebkit-kafka`,
//! `dreamwebkit-mqtt`) or re-exported through this umbrella crate behind feature flags:
//! - `postgres`: embedded PostgreSQL migration runner (`migrate`, `migrate_all`, `pending_all`, `MigrationModule`).
//! - `email`: pluggable outbound email abstraction (`EmailSender`) and `MockEmailSender`.
//! - `smtp`: SMTP email sender implementation via `lettre` (implies `email`).
//! - `user`: user model, registration, authentication, JWT, sessions, password reset (implies `postgres`, `email`).
//! - `stripe`: Stripe checkout, refunds, and webhook verification/dispatch.
//! - `subscription`: Stripe Billing subscriptions submodule (implies `stripe`).
//! - `search`: Elasticsearch client wrapper with dev and secure cluster support.
//! - `cron`: UTC 6-field cron job scheduler (`CronJobService`, `cronjob_register`) with overlap protection, panic isolation, and graceful shutdown.
//! - `redis`: Redis caching service with TTL jitter, singleflight stampede protection, negative caching, tag/prefix invalidation, and Axum response cache middleware.
//! - `storage`: S3-compatible object storage service (`StorageService`) and presigned upload/download URL generation via OpenDAL.
//! - `kafka`: Kafka producer, consumer, and topic admin client (`KafkaProducer`, `KafkaConsumer`, `KafkaAdmin`) supporting `PLAINTEXT` and `SASL_SSL` (`SCRAM-SHA-512`).
//! - `mqtt`: MQTT publisher and subscriber client (`MqttPublisher`, `MqttSubscriber`) supporting plaintext and TLS with username/password authentication.
//! - `axum` (enabled by default): Axum extractors, middleware, and handlers.

#[cfg(feature = "postgres")]
mod migrate_all;
#[cfg(feature = "postgres")]
mod migration_module;

#[cfg(feature = "postgres")]
pub use dreamwebkit_migrate as migrate;
#[cfg(feature = "postgres")]
pub use migrate_all::{migrate_all, pending_all};
#[cfg(feature = "postgres")]
pub use migration_module::MigrationModule;

#[cfg(feature = "cron")]
pub use dreamwebkit_cron as cron;

#[cfg(feature = "email")]
pub use dreamwebkit_email as email;

#[cfg(feature = "kafka")]
pub use dreamwebkit_kafka as kafka;

#[cfg(feature = "mqtt")]
pub use dreamwebkit_mqtt as mqtt;

#[cfg(feature = "redis")]
pub use dreamwebkit_redis as redis;

#[cfg(feature = "search")]
pub use dreamwebkit_search as search;

#[cfg(feature = "storage")]
pub use dreamwebkit_storage as storage;

#[cfg(feature = "stripe")]
pub use dreamwebkit_stripe as stripe;

#[cfg(feature = "user")]
pub use dreamwebkit_user as user;
