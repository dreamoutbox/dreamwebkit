# dreamwebkit-stripe

Reusable Stripe REST client and webhook dispatcher for Rust and Axum:

- Product and Price CRUD (`create`, `get`, `list`, `update`, `archive`) on `StripeService`.
- One-time Checkout sessions and full/partial refunds with `Idempotency-Key` support.
- Constant-time HMAC-SHA256 webhook signature verification, `on_event` async handler registry, and Axum handler (`axum` feature).
- Optional `subscription` submodule (`subscription` feature) for Stripe Billing checkout, customer portal, cancel/plan changes, PostgreSQL migration, and webhook sync.
