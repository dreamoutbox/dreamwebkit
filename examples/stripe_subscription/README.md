# stripe_subscription

Runs `User` + `Subscription` migrations, demonstrates syncing subscription webhook events into PostgreSQL via `PgSubscriptionRepository`, and optionally creates a Stripe Checkout session in `subscription` mode when `STRIPE_SECRET_KEY` and `STRIPE_PRICE_ID` are set.

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)
- `STRIPE_SECRET_KEY` (optional, `sk_test_...`)
- `STRIPE_PRICE_ID` (optional, `price_...`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example stripe_subscription --features "user,subscription"
```
