# dreamwebkit-migrate

Embedded PostgreSQL migration runner with per-module tracking tables, PostgreSQL transaction advisory locks, SHA-256 checksum verification, and read-only `pending` inspection.

Designed so reusable crates can run their own SQL migrations alongside a host application's `_sqlx_migrations` table without collisions.
