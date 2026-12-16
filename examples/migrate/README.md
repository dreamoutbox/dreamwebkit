# migrate

Runs `dreamwebkit::pending_all` and `dreamwebkit::migrate_all` against PostgreSQL.

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example migrate --features "user,subscription"
```
