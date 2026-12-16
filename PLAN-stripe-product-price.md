# PLAN: stripe-product-price - Full CRUD for Stripe Products and Prices

Repo state: `dreamwebkit-stripe` (`crates/stripe`) supports one-time Checkout Sessions, Refunds, Webhooks, and optional Subscriptions (`subscription` feature). `examples/stripe_subscription/main.rs` currently requires a pre-created `STRIPE_PRICE_ID` environment variable.

## Design decisions
- Place Product and Price APIs on core `StripeService` (under the base `stripe` feature, not gated behind `subscription`) because Stripe Products and Prices apply to both one-time and recurring billing.
- Follow the repository's one-type-per-file rule under `crates/stripe/src/product/`, `crates/stripe/src/price/`, and `crates/stripe/src/client/`, re-exporting all public types from `crates/stripe/src/lib.rs` (surfaced as `dreamwebkit::stripe::*`).
- Support full CRUD on `StripeService`: `create`, `get`, `list`, `update`, and `archive` for both Products and Prices.
- Use archiving (`active = false` via `POST /v1/products/{id}` and `POST /v1/prices/{id}`) rather than `DELETE`: Stripe forbids deleting Prices entirely and forbids deleting Products that have Prices attached.
- Use a shared `StripeList<T>` response envelope (`data: Vec<T>`, `has_more: bool`) for `list_products` and `list_prices`.
- Represent Stripe's recurring interval with a closed `BillingInterval` enum (`Day`, `Week`, `Month`, `Year`) and `PriceRecurring` struct shared across `CreatePriceRequest` and `StripePrice`.
- Validate inputs locally before hitting Stripe (`StripeError::InvalidRequest`): non-empty required strings/IDs, `unit_amount_cents >= 0` (allows free `$0` plans), `interval_count != Some(0)`, and list `limit` within `1..=100`.
- Leave `PLAN-dreamwebkit.md` untouched; track this work in `PLAN-stripe-product-price.md`.

## Phases

### Phase 1: Shared list envelope and query helper [STATUS: DONE]
- Goal: Add generic Stripe list deserialization and query-parameter GET support to `StripeService`.
- Tasks:
  - [x] Add `crates/stripe/src/client/stripe_list.rs` defining `StripeList<T>` (`data: Vec<T>`, `has_more: bool`) with `is_empty()` and `len()` helpers; export from `crates/stripe/src/client/mod.rs` and `crates/stripe/src/lib.rs`
  - [x] Remove `#[cfg(feature = "subscription")]` from `StripeService::get` in `crates/stripe/src/client/stripe_service.rs` and add `pub(crate) async fn get_with_query<T: DeserializeOwned>(&self, path: &str, query: &[(String, String)]) -> Result<T, StripeError>` using `reqwest`'s `.query(query)`
- Done when: `cargo check -p dreamwebkit-stripe --no-default-features`, `cargo check -p dreamwebkit-stripe --all-features`, and `./scripts/lint.sh` pass.

### Phase 2: Stripe Product CRUD (create, get, list, update, archive) [STATUS: DONE]
- Goal: Support creating, retrieving, listing, updating, and archiving Stripe Products via `StripeService`.
- Tasks:
  - [x] Create `crates/stripe/src/product/` with one type per file:
    - `mod.rs` (module decls and explicit re-exports only)
    - `create_product_request.rs` (`CreateProductRequest`: `name`, `description`, `active`, `metadata`, `idempotency_key`; derives `Default`)
    - `update_product_request.rs` (`UpdateProductRequest`: `name`, `description`, `active`, `metadata`, `idempotency_key`; derives `Default`)
    - `list_products_request.rs` (`ListProductsRequest`: `active`, `limit`, `starting_after`; derives `Default`)
    - `stripe_product.rs` (`StripeProduct`: `id`, `name`, `description`, `active`, `metadata`)
  - [x] Re-export Product types in `crates/stripe/src/lib.rs`
  - [x] Add methods to `StripeService` in `crates/stripe/src/client/stripe_service.rs`:
    - `create_product(&self, request: &CreateProductRequest) -> Result<StripeProduct, StripeError>` (`POST /v1/products`)
    - `get_product(&self, product_id: &str) -> Result<StripeProduct, StripeError>` (`GET /v1/products/{id}`)
    - `list_products(&self, request: &ListProductsRequest) -> Result<StripeList<StripeProduct>, StripeError>` (`GET /v1/products`)
    - `update_product(&self, product_id: &str, request: &UpdateProductRequest) -> Result<StripeProduct, StripeError>` (`POST /v1/products/{id}`)
    - `archive_product(&self, product_id: &str) -> Result<StripeProduct, StripeError>` (`POST /v1/products/{id}` with `active=false`)
  - [x] Add `wiremock` integration tests in `crates/stripe/tests/product_test.rs` covering create (form fields + `Idempotency-Key`), get, list (query params + `has_more`), update, archive, local validation errors, and Stripe API error mapping
- Done when: `cargo nextest run --test-threads 1 --fail-fast -p dreamwebkit-stripe --test product_test` and `./scripts/lint.sh` pass.

### Phase 3: Stripe Price CRUD (create, get, list, update, archive) [STATUS: TODO]
- Goal: Support creating (one-time and recurring), retrieving, listing, updating, and archiving Stripe Prices via `StripeService`.
- Tasks:
  - [ ] Create `crates/stripe/src/price/` with one type per file:
    - `mod.rs` (module decls and explicit re-exports only)
    - `billing_interval.rs` (`BillingInterval`: `Day`, `Week`, `Month`, `Year` with `as_str()`)
    - `price_recurring.rs` (`PriceRecurring`: `interval: BillingInterval`, `interval_count: Option<u32>` with `PriceRecurring::new(interval)`)
    - `create_price_request.rs` (`CreatePriceRequest`: `product_id`, `currency` defaulting to `DEFAULT_CURRENCY`, `unit_amount_cents`, `recurring`, `nickname`, `lookup_key`, `active`, `metadata`, `idempotency_key`; implements `Default`)
    - `update_price_request.rs` (`UpdatePriceRequest`: `active`, `nickname`, `lookup_key`, `metadata`, `idempotency_key`; derives `Default`)
    - `list_prices_request.rs` (`ListPricesRequest`: `product_id`, `active`, `lookup_key`, `limit`, `starting_after`; derives `Default`)
    - `stripe_price.rs` (`StripePrice`: `id`, `product`, `currency`, `unit_amount`, `active`, `nickname`, `lookup_key`, `recurring`, `metadata`)
  - [ ] Re-export Price types in `crates/stripe/src/lib.rs`
  - [ ] Add methods to `StripeService` in `crates/stripe/src/client/stripe_service.rs`:
    - `create_price(&self, request: &CreatePriceRequest) -> Result<StripePrice, StripeError>` (`POST /v1/prices`, encoding `recurring[interval]` / `recurring[interval_count]` only when `recurring` is `Some`)
    - `get_price(&self, price_id: &str) -> Result<StripePrice, StripeError>` (`GET /v1/prices/{id}`)
    - `list_prices(&self, request: &ListPricesRequest) -> Result<StripeList<StripePrice>, StripeError>` (`GET /v1/prices`, encoding `lookup_key` as `lookup_keys[0]`)
    - `update_price(&self, price_id: &str, request: &UpdatePriceRequest) -> Result<StripePrice, StripeError>` (`POST /v1/prices/{id}`)
    - `archive_price(&self, price_id: &str) -> Result<StripePrice, StripeError>` (`POST /v1/prices/{id}` with `active=false`)
  - [ ] Add `wiremock` integration tests in `crates/stripe/tests/price_test.rs` covering recurring price creation, one-time / `$0` price creation, get, list (product/active/lookup_key/limit filters), update, archive, local validation errors (`unit_amount_cents < 0`, `interval_count == Some(0)`, `limit` out of `1..=100`, empty IDs), and Stripe API error mapping
- Done when: `cargo nextest run --test-threads 1 --fail-fast -p dreamwebkit-stripe --test price_test` and `./scripts/lint.sh` pass.

### Phase 4: Update `examples/stripe_subscription` and docs [STATUS: TODO]
- Goal: Remove `STRIPE_PRICE_ID` from the subscription example by creating a Stripe Product and recurring Price first, and update crate/example documentation.
- Tasks:
  - [ ] Update `examples/stripe_subscription/main.rs`: remove `STRIPE_PRICE_ID`; when `STRIPE_SECRET_KEY` is set (non-empty and not `sk_test_replace...`), call `stripe.create_product(...)` for `"Pro Plan"`, call `stripe.create_price(...)` for a monthly recurring USD price (`1900` cents, `BillingInterval::Month`), pass the created `price.id` to `SubscriptionService::create_checkout_session`, and reuse that `price.id` (falling back to `"price_pro"` offline) in the local PostgreSQL webhook sync payload
  - [ ] Update `examples/stripe_subscription/README.md`: remove `STRIPE_PRICE_ID` and document that the example creates a Product, recurring Price, and Checkout Session automatically when `STRIPE_SECRET_KEY` is provided
  - [ ] Update `crates/stripe/README.md` to mention Product and Price CRUD support
- Done when: `cargo build --examples --all-features`, `cargo nextest run --test-threads 1 --fail-fast -p dreamwebkit-stripe --test checkout_refund_test --test webhook_test --test product_test --test price_test`, `cargo test --doc -p dreamwebkit-stripe --all-features`, and `./scripts/lint.sh` all pass; `rg "STRIPE_PRICE_ID"` returns zero matches.

## Unknowns, risks, assumptions
- Stripe Prices are immutable on `unit_amount`, `currency`, `product`, and `recurring`; changing billing terms requires creating a new Price and archiving the old one (`archive_price`), so `UpdatePriceRequest` intentionally exposes only mutable fields (`active`, `nickname`, `lookup_key`, `metadata`).
- Running `examples/stripe_subscription` repeatedly with a live `STRIPE_SECRET_KEY` creates a new test Product and recurring Price on each run (acceptable for a runnable example; consumers in production typically seed once or look up via `lookup_key`).
- `StripeProduct` and `StripePrice` deserialize `product` as a string ID (standard unexpanded Stripe response); `expand[]` is out of scope unless needed later.
