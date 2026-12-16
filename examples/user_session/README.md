# user_session

Axum HTTP server demonstrating cookie-based session authentication (`POST /register`, `POST /login`, `GET /me`, `POST /logout`).

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)
- `BIND_ADDR` (default: `127.0.0.1:3001`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example user_session --features "user,axum"
```
