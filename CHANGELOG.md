# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-16

### Added
- Workspace layout with standalone crates (`dreamwebkit-migrate`, `dreamwebkit-email`, `dreamwebkit-user`, `dreamwebkit-stripe`, `dreamwebkit-search`) and feature-gated umbrella crate `dreamwebkit`.
- `dreamwebkit-migrate`: embedded PostgreSQL migration runner with per-module tracking tables, advisory locks, SHA-256 checksum validation, and `pending` checks.
- `dreamwebkit-email`: pluggable `EmailSender` trait, `EmailMessage`, `MockEmailSender`, and optional `SmtpEmailSender` via `lettre` (`smtp` feature).
- `dreamwebkit-user`: `User` (`BIGINT` identity PK + `UUID`), Argon2id hashing, email normalization/validation, `UserService` (`register`, `authenticate`, `login` via `LoginIdentifier`, lookups), HS256 JWT signing/verification + Axum middleware/extractor, cookie sessions + logout, and single-use password reset.
- `dreamwebkit-stripe`: one-time Checkout sessions, full/partial refunds with idempotency keys, constant-time HMAC-SHA256 webhook verification and async `on_event` dispatcher with Axum handler, and feature-gated `subscription` submodule with Postgres migration and webhook sync.
- `dreamwebkit-search`: Elasticsearch 9 client (`elasticsearch` crate + `reqwest` fallback) supporting unauthenticated dev clusters and TLS + Basic/API-key auth, index/alias management, document CRUD, bulk indexing, `search_after` pagination, terms aggregations, completion suggest, and zero-downtime reindex helper.
- Ten per-topic runnable examples under `examples/<topic>/` and Docker Compose stack (Postgres 18, Adminer, dev ES 9, TLS-secured ES 9).
