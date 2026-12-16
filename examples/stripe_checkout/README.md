# stripe_checkout

Creates a one-time Stripe Checkout session (and optionally issues a partial refund if `STRIPE_REFUND_PAYMENT_ID` is provided).

## Environment
- `STRIPE_SECRET_KEY` (required, test key `sk_test_...`)
- `STRIPE_REFUND_PAYMENT_ID` (optional, `pi_...` or `ch_...`)

## Run
```sh
STRIPE_SECRET_KEY=sk_test_... cargo run --example stripe_checkout --features stripe
```
