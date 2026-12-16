//! Reusable Rust web building blocks for Axum and PostgreSQL.
//!
//! Enable only the features you need:
//! - `user`: user model, registration, authentication, JWT, sessions, password reset.
//! - `smtp`: SMTP email sender implementation via `lettre` (implies `user`).
//! - `stripe`: Stripe checkout, refunds, and webhook verification/dispatch.
//! - `subscription`: Stripe Billing subscriptions submodule (implies `stripe`).
//! - `search`: Elasticsearch client wrapper with dev and secure cluster support.
//! - `axum` (enabled by default): Axum extractors, middleware, and handlers.

#[cfg(feature = "search")]
pub mod search;

#[cfg(feature = "stripe")]
pub mod stripe;

#[cfg(feature = "user")]
pub mod user;
