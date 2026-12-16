use dreamwebkit_migrate::{MigrateError, Migration, MigrationReport, MigrationRunner};
use sqlx::PgPool;

const MIGRATIONS: &[Migration] = &[];

const RUNNER: MigrationRunner = MigrationRunner::new(
    "subscription",
    "_dreamwebkit_subscription_migrations",
    MIGRATIONS,
);

/// Applies all pending database migrations for the `stripe::subscription` module.
pub async fn migrate(pool: &PgPool) -> Result<MigrationReport, MigrateError> {
    RUNNER.migrate(pool).await
}

/// Returns migrations for the `stripe::subscription` module that have not yet been applied.
pub async fn pending_migrations(pool: &PgPool) -> Result<Vec<Migration>, MigrateError> {
    RUNNER.pending(pool).await
}
