use dreamwebkit_migrate::{MigrateError, Migration, MigrationReport, MigrationRunner};
use sqlx::PgPool;

const MIGRATIONS: &[Migration] = &[
    Migration::new(
        1,
        "create users table",
        include_str!("../migrations/0001_create_users.sql"),
    ),
    Migration::new(
        2,
        "create user_sessions table",
        include_str!("../migrations/0002_create_user_sessions.sql"),
    ),
    Migration::new(
        3,
        "create password_reset_tokens table",
        include_str!("../migrations/0003_create_password_reset_tokens.sql"),
    ),
];

const RUNNER: MigrationRunner =
    MigrationRunner::new("user", "_dreamwebkit_user_migrations", MIGRATIONS);

/// Applies all pending database migrations for the `user` module.
pub async fn migrate(pool: &PgPool) -> Result<MigrationReport, MigrateError> {
    RUNNER.migrate(pool).await
}

/// Returns migrations for the `user` module that have not yet been applied.
pub async fn pending_migrations(pool: &PgPool) -> Result<Vec<Migration>, MigrateError> {
    RUNNER.pending(pool).await
}
