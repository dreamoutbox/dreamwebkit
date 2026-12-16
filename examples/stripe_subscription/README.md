# stripe_subscription

Runs `User` + `Subscription` migrations, demonstrates syncing subscription webhook events into PostgreSQL via `PgSubscriptionRepository`, and when `STRIPE_SECRET_KEY` is set, creates a Stripe Product, a monthly recurring Price, and a Stripe Checkout session in `subscription` mode automatically.

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)
- `STRIPE_SECRET_KEY` (optional, `sk_test_...`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example stripe_subscription --features "user,subscription"
```
