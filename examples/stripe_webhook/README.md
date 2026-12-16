# stripe_webhook

Axum HTTP server exposing `POST /webhooks/stripe` with HMAC-SHA256 signature verification and async event handlers for `checkout.session.completed` and `charge.refunded`.

## Environment
- `STRIPE_WEBHOOK_SECRET` (required in real use, `whsec_...`)
- `STRIPE_SECRET_KEY` (optional)
- `BIND_ADDR` (default: `127.0.0.1:3002`)

## Run
```sh
STRIPE_WEBHOOK_SECRET=whsec_... cargo run --example stripe_webhook --features "stripe,axum"
```
