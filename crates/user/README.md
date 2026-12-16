# dreamwebkit-user

Reusable user management, Argon2id password authentication, HS256 JWT auth, database-backed cookie sessions, and single-use password reset with pluggable email delivery (`MockEmailSender` + optional `SmtpEmailSender` via `lettre`).

Includes embedded PostgreSQL migrations (`migrate(&pool)`) and optional Axum middleware and extractors (enabled by default via the `axum` feature).
