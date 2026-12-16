use std::env;

use anyhow::Result;
use dreamwebkit::{MigrationModule, migrate_all, pending_all};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://dream:dream@localhost:5432/dream".to_owned());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    let modules = [MigrationModule::User, MigrationModule::Subscription];

    let pending = pending_all(&pool, &modules).await?;
    for (module, migrations) in &pending {
        tracing::info!(
            ?module,
            pending_count = migrations.len(),
            "checked pending migrations"
        );
    }

    let reports = migrate_all(&pool, &modules).await?;
    for report in reports {
        tracing::info!(
            module = %report.module,
            applied = ?report.applied,
            up_to_date = report.is_up_to_date(),
            "migration run completed"
        );
    }

    Ok(())
}
