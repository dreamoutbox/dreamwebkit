# PLAN: dreamwebkit - reusable Rust crate (axum + PostgreSQL)

Repo state: only `docker-compose.yml` (postgres:18, adminer, elasticsearch 9.x with security off). No Cargo project yet.

## Design decisions
- Cargo workspace with member crates under `crates/<topic>` (`crates/migrate` -> `dreamwebkit-migrate`, `crates/user` -> `dreamwebkit-user`, `crates/stripe` -> `dreamwebkit-stripe`, `crates/search` -> `dreamwebkit-search`) plus a thin umbrella facade crate `dreamwebkit` at the repo root that re-exports them behind short module names (`dreamwebkit::user`, `dreamwebkit::stripe`, `dreamwebkit::stripe::subscription`, `dreamwebkit::search`, `dreamwebkit::migrate`). Works both via crates.io (using `dreamwebkit-*` names) and via `git = "..."` dependency, and lets consumers pull either a single crate or the umbrella crate. Features on `dreamwebkit`: `user`, `stripe`, `subscription` (implies `stripe`), `search`, `axum` (default on), `smtp`.
- Axum only for now. Framework-specific code lives in `axum` submodules (`user::axum`, `stripe::axum`) behind the `axum` feature; core logic is framework-free so other frameworks can be added later.
- Database: integer primary keys (`BIGINT GENERATED ALWAYS AS IDENTITY`) on every table; `users` also has a unique `uuid` column (public/external id). Consumers reference `users.id` via foreign keys from their own tables; the crate owns and migrates `users` and its own tables only.
- Migrations: embedded SQL per module with a public `migrate(&PgPool)` function per module (`user::migrate`, `stripe::subscription::migrate`) plus a top-level `dreamwebkit::migrate_all(&pool, &[modules])`. Uses `sqlx::migrate!` with a dedicated tracking table per module (e.g. `_dreamwebkit_user_migrations`) so it does not collide with the consumer's own `_sqlx_migrations`. Idempotent: checks applied versions, runs only pending ones, errors on checksum mismatch. Also `pending_migrations()` for check-only.
- Storage behind traits (`UserRepository`, etc.) with `sqlx` Postgres impl and in-memory impl for tests. Email behind `EmailSender` trait (`SmtpEmailSender`, `MockEmailSender`).
- Stripe: REST via `reqwest` + manual HMAC webhook verification (no dependable official SDK). Mirrors Go `stripekit` API.
- Elasticsearch: use the official `elasticsearch` crate for everything it supports; where a feature is missing or version-mismatched with ES 9, implement it ourselves with `reqwest` behind the same `SearchService` API. Support no-auth (dev), basic auth, API key, and CA cert/TLS.
- Examples in `examples/<topic>/` (each its own folder with `main.rs`), not one flat example.
- Docs: crates.io-ready metadata (license, description, repository, keywords, categories, `rust-version`, docs.rs feature config).

## Phases

### Phase 1: Crate scaffold, compose and scripts [STATUS: DONE]
- Goal: Buildable empty crate with tooling and dev services.
- Tasks:
  - [x] `Cargo.toml` (package metadata for crates.io, feature flags above), `src/lib.rs`, empty feature-gated module files
  - [x] `rust-toolchain.toml`, `.gitignore`, `.env.example`, rustfmt/clippy config, `LICENSE`
  - [x] `docker-compose.yml`: keep `elasticsearch` (dev, security off) and add `elasticsearch-secure` (security on, `ELASTIC_PASSWORD`, TLS, different host port e.g. 9201, own volume); put any multi-step healthcheck/setup in a script file under `scripts/`
  - [x] `scripts/`: `compose-up.sh`, `compose-down.sh`, `build.sh`, `test.sh` (all feature combos), `lint.sh` (header comment + usage)
- Done when: `scripts/build.sh` and `scripts/test.sh` pass; `scripts/compose-up.sh` brings up both ES services healthy.

### Phase 2: Migration runner [STATUS: DONE]
- Goal: gorm-AutoMigrate-style function callable from app code.
- Tasks:
  - [x] Shared `migrate` helper module: run embedded migrations for a named module with its own tracking table; `pending` check; checksum validation
  - [x] Public API: per-module `migrate(&pool)` and `dreamwebkit::migrate_all`
  - [x] Integration tests (Postgres): fresh DB, re-run is no-op, partial applied, checksum mismatch errors, coexists with consumer's own sqlx migrations
- Done when: tests pass against compose Postgres.

### Phase 3: user domain and password hashing [STATUS: TODO]
- Goal: Base user model and credential logic without I/O.
- Tasks:
  - [ ] `User` struct (`id: i64`, `uuid: Uuid`, email, password_hash, created_at, updated_at); doc that consumers FK to `users.id`
  - [ ] `UserError` enum (thiserror)
  - [ ] argon2 hash/verify, email normalization/validation
  - [ ] `UserRepository` trait (create, find_by_id, find_by_uuid, find_by_email, update_password) + in-memory impl
  - [ ] Unit tests
- Done when: `cargo test --features user` passes.

### Phase 4: Postgres repository and user service [STATUS: TODO]
- Goal: register, login, get user.
- Tasks:
  - [ ] Migration `users` (id identity PK, uuid unique default, unique `lower(email)`); wired into `user::migrate`
  - [ ] `PgUserRepository`
  - [ ] `UserService`: `register`, `authenticate(user_id, password)` (core password check), `login(LoginIdentifier, password)` (lookup then `authenticate`), `get_by_id`, `get_by_uuid`, `get_by_email`
  - [ ] `LoginIdentifier` enum (`Email`, `Uuid`; `#[non_exhaustive]` so `Username` can be added later)
  - [ ] Login returns one generic invalid-credentials error for unknown user and wrong password; dummy argon2 hash when user not found (no enumeration or timing leak)
  - [ ] Integration tests (separate file) on in-memory and Postgres repos
- Done when: tests pass; duplicate email, wrong password and unknown user (same error) covered; a test table in the consumer style with FK to `users.id` works.

### Phase 5: JWT auth (axum) [STATUS: TODO]
- Goal: sign tokens and authenticate requests.
- Tasks:
  - [ ] `JwtConfig` (secret, issuer, ttl), `sign_jwt(user)`, `verify_jwt`
  - [ ] Axum middleware + `AuthUser` extractor from `Authorization: Bearer`
  - [ ] Tests with `tower::ServiceExt`: valid, expired, tampered, missing
- Done when: tests pass.

### Phase 6: Session-cookie auth and logout (axum) [STATUS: TODO]
- Goal: cookie sessions.
- Tasks:
  - [ ] Migration `user_sessions` (integer PK, `user_id` FK, token hash, expiry); `SessionRepository` trait + Pg impl
  - [ ] Create session and set cookie (HttpOnly, Secure, SameSite configurable)
  - [ ] Axum cookie middleware/extractor; `logout` deletes session and clears cookie
  - [ ] Tests: set, auth, expired, logout
- Done when: login, protected route, logout, 401 flow verified in test.

### Phase 7: Forgot / reset password [STATUS: TODO]
- Goal: pluggable email reset flow.
- Tasks:
  - [ ] `EmailSender` trait, `EmailMessage`, `MockEmailSender`
  - [ ] `SmtpEmailSender` (lettre) behind `smtp`; optional mailpit in compose for tests
  - [ ] Migration `password_reset_tokens` (hashed, single use, expiry); `request_password_reset` (no user enumeration), `reset_password`
  - [ ] Tests with mock sender; used and expired tokens rejected
- Done when: tests pass.

### Phase 8: stripe checkout and refund [STATUS: TODO]
- Goal: Rust equivalents of Go `CreateCheckoutSession` and `Refund`.
- Tasks:
  - [ ] `StripeService::new(secret_key)`, `StripeError`
  - [ ] `CheckoutSessionRequest` / response; `RefundRequest` with reason enum and idempotency key header
  - [ ] `wiremock` tests for form encoding and error mapping
- Done when: tests pass.

### Phase 9: stripe webhooks (axum) [STATUS: TODO]
- Goal: verified event dispatch.
- Tasks:
  - [ ] Signature verification (timestamp tolerance, HMAC-SHA256, constant-time compare), secret passed as input
  - [ ] `EventType` enum, `WebhookEvent`, `on_event(type, async handler)`, `handle_webhook`
  - [ ] Axum handler: 400 bad signature, 500 on handler error (Stripe retries)
  - [ ] Tests with signed fixtures for `checkout.session.completed` and `charge.refunded`
- Done when: tests pass.

### Phase 10: stripe::subscription module [STATUS: TODO]
- Goal: subscriptions in a separate feature-gated submodule.
- Tasks:
  - [ ] Checkout session in `subscription` mode (price id, quantity, trial days), customer portal session
  - [ ] Cancel (immediate or at period end), change plan/price, get subscription
  - [ ] Events: `customer.subscription.created/updated/deleted`, `invoice.paid`, `invoice.payment_failed` added to `EventType`
  - [ ] Migration `subscriptions` (integer PK, `user_id` FK to `users.id`, stripe ids, status, period end); `subscription::migrate`; repository + helper to sync from webhook events
  - [ ] Tests (wiremock + Postgres)
- Done when: tests pass; building without `subscription` feature still works.

### Phase 11: search core (Elasticsearch) [STATUS: TODO]
- Goal: connect (dev and secure) and search.
- Tasks:
  - [ ] `SearchService::new(config)` using `elasticsearch` crate; `SearchConfig` with auth enum: None / Basic / ApiKey, optional CA cert and cert-verify toggle
  - [ ] `search<T>(index, SearchRequest{text, fields, filters, from/size, sort, highlight})` returning typed hits + total
  - [ ] Document any gap vs ES 9 and the `reqwest` fallback path (thin internal helper, used only when the crate lacks the call)
  - [ ] Integration tests (separate file) against both compose ES services
- Done when: index a doc then find it on both the dev and secure instances.

### Phase 12: search extras [STATUS: TODO]
- Goal: commonly needed operations.
- Tasks:
  - [ ] Index management: `create_index` (settings/mappings), `delete_index`, `index_exists`, aliases
  - [ ] Documents: `index_document`, `get_document`, `update_document`, `delete_document`
  - [ ] `bulk_index`, `refresh`, `search_after` pagination, terms aggregations, suggest/autocomplete
  - [ ] Reindex-from-Postgres pattern helper/doc
  - [ ] `reqwest` fallback for anything the crate does not cover
- Done when: integration tests pass for each op.

### Phase 13: Examples [STATUS: TODO]
- Goal: runnable per-topic examples.
- Tasks:
  - [ ] `examples/user_jwt/`, `examples/user_session/`, `examples/password_reset/`
  - [ ] `examples/stripe_checkout/`, `examples/stripe_webhook/`, `examples/stripe_subscription/`
  - [ ] `examples/search_basic/`, `examples/search_secure/`
  - [ ] `examples/migrate/` (calling `migrate_all`) and `examples/extend_user/` (consumer table with FK to `users.id`)
  - [ ] Each has a short README with run command and needed features/env
- Done when: every example builds via `cargo build --examples --all-features`; key ones run against compose.

### Phase 14: Docs, CI, publish readiness [STATUS: TODO]
- Goal: ready for crates.io and git consumption.
- Tasks:
  - [ ] README (install via crates.io and `git =` snippets, feature table), rustdoc on all public items, CHANGELOG
  - [ ] CI: fmt, clippy, tests over feature matrix with compose services
  - [ ] `cargo publish --dry-run` and `cargo package` file list check (migrations included); tag/versioning notes
  - [ ] Verify crate name availability on crates.io
- Done when: CI green; dry-run publish succeeds; a scratch project imports via git and path.

## Unknowns, risks, assumptions
- Assumed a single feature-gated crate (see above) instead of a workspace of separate crates; say so if you want separate crates (naming on crates.io would then need prefixes).
- Crate name `dreamwebkit` assumed; check availability before publishing.
- `sqlx` chosen (runtime-checked queries, no offline data for consumers). Say if you prefer another ORM.
- The `elasticsearch` crate may lag ES 9 compatibility; the `reqwest` fallback covers gaps, to be confirmed in Phase 11.
- Subscriptions assume Stripe Billing with pre-created Price ids.
