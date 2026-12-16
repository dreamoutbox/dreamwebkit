# extend_user

Demonstrates extending `dreamwebkit`'s `users` table with a consumer-owned `example_user_profiles` table linked via `REFERENCES users(id)`.

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example extend_user --features user
```
