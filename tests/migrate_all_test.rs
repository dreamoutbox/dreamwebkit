#![cfg(all(feature = "user", feature = "subscription"))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;

use dreamwebkit::{MigrationModule, migrate_all, pending_all};
use sqlx::Executor;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

const DEFAULT_DATABASE_URL: &str = "postgres://dream:dream@localhost:5432/dream";

#[tokio::test]
async fn migrate_all_runs_enabled_modules() {
    let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .expect("connect postgres");

    let schema = format!("test_all_{}", Uuid::new_v4().simple());
    admin
        .execute(format!("CREATE SCHEMA {schema}").as_str())
        .await
        .expect("create schema");

    let schema_for_hook = schema.clone();
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .after_connect(move |conn, _meta| {
            let s = schema_for_hook.clone();
            Box::pin(async move {
                conn.execute(format!("SET search_path TO {s}").as_str())
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .expect("connect schema pool");

    let modules = [MigrationModule::User, MigrationModule::Subscription];
    let pending = pending_all(&pool, &modules)
        .await
        .expect("check pending_all");
    assert_eq!(pending.len(), 2);

    let reports = migrate_all(&pool, &modules).await.expect("run migrate_all");
    assert_eq!(reports.len(), 2);

    // Re-running should always be up to date.
    let rerun = migrate_all(&pool, &modules)
        .await
        .expect("rerun migrate_all");
    assert!(rerun.iter().all(|report| report.is_up_to_date()));

    pool.close().await;
    admin
        .execute(format!("DROP SCHEMA IF EXISTS {schema} CASCADE").as_str())
        .await
        .expect("drop schema");
    admin.close().await;
}
