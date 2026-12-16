# user_jwt

Axum HTTP server demonstrating registration, login returning an HS256 JWT, and a protected `/me` route using `jwt_auth_middleware` and `AuthUser`.

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)
- `JWT_SECRET` (default: dev secret)
- `BIND_ADDR` (default: `127.0.0.1:3000`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example user_jwt --features "user,axum"
```
