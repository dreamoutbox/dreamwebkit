//! Reusable Rust web building blocks for Axum and PostgreSQL.
//!
//! Each topic is available either as a standalone workspace crate (`dreamwebkit-user`,
//! `dreamwebkit-stripe`, `dreamwebkit-search`, `dreamwebkit-migrate`) or re-exported
//! through this umbrella crate behind feature flags:
//! - `user`: user model, registration, authentication, JWT, sessions, password reset.
//! - `smtp`: SMTP email sender implementation via `lettre` (implies `user`).
//! - `stripe`: Stripe checkout, refunds, and webhook verification/dispatch.
//! - `subscription`: Stripe Billing subscriptions submodule (implies `stripe`).
//! - `search`: Elasticsearch client wrapper with dev and secure cluster support.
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

#[cfg(feature = "search")]
pub use dreamwebkit_search as search;

#[cfg(feature = "stripe")]
pub use dreamwebkit_stripe as stripe;

#[cfg(feature = "user")]
pub use dreamwebkit_user as user;
