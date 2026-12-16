# dreamwebkit-user

Reusable user management, Argon2id password authentication, HS256 JWT auth, database-backed cookie sessions, and single-use password reset powered by `dreamwebkit-email`'s `EmailSender` trait.

Includes embedded PostgreSQL migrations (`migrate(&pool)`) and optional Axum middleware and extractors (enabled by default via the `axum` feature).
