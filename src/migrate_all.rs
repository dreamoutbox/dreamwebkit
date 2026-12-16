use dreamwebkit_migrate::{MigrateError, Migration, MigrationReport};
use sqlx::PgPool;

use crate::MigrationModule;

/// Runs all pending embedded migrations for the requested `modules` in order.
///
/// Each module records applied versions in its own tracking table, avoiding
/// conflicts with the application's own `_sqlx_migrations` table.
pub async fn migrate_all(
    pool: &PgPool,
    modules: &[MigrationModule],
) -> Result<Vec<MigrationReport>, MigrateError> {
    #[cfg(not(any(feature = "user", feature = "subscription")))]
    let _ = pool;

    let mut reports = Vec::with_capacity(modules.len());
    for module in modules {
        let report = match *module {
            #[cfg(feature = "user")]
            MigrationModule::User => dreamwebkit_user::migrate(pool).await?,
            #[cfg(feature = "subscription")]
            MigrationModule::Subscription => {
                dreamwebkit_stripe::subscription::migrate(pool).await?
            }
        };
        reports.push(report);
    }
    Ok(reports)
}

/// Checks pending embedded migrations for the requested `modules` without applying them.
pub async fn pending_all(
    pool: &PgPool,
    modules: &[MigrationModule],
) -> Result<Vec<(MigrationModule, Vec<Migration>)>, MigrateError> {
    #[cfg(not(any(feature = "user", feature = "subscription")))]
    let _ = pool;

    let mut results = Vec::with_capacity(modules.len());
    for module in modules {
        let pending = match *module {
            #[cfg(feature = "user")]
            MigrationModule::User => dreamwebkit_user::pending_migrations(pool).await?,
            #[cfg(feature = "subscription")]
            MigrationModule::Subscription => {
                dreamwebkit_stripe::subscription::pending_migrations(pool).await?
            }
        };
        results.push((*module, pending));
    }
    Ok(results)
}
