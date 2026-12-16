#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;

use dreamwebkit_migrate::{MigrateError, Migration, MigrationRunner};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use uuid::Uuid;

const DEFAULT_DATABASE_URL: &str = "postgres://dream:dream@localhost:5432/dream";

struct TestSchema {
    admin_pool: PgPool,
    pool: PgPool,
    schema_name: String,
}

impl TestSchema {
    async fn create() -> Self {
        let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());
        let admin_pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .expect("connect to postgres");

        let schema_name = format!("test_mig_{}", Uuid::new_v4().simple());
        let create_schema = format!("CREATE SCHEMA {schema_name}");
        admin_pool
            .execute(create_schema.as_str())
            .await
            .expect("create isolated test schema");

        let schema_for_hook = schema_name.clone();
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .after_connect(move |conn, _meta| {
                let schema = schema_for_hook.clone();
                Box::pin(async move {
                    let sql = format!("SET search_path TO {schema}");
                    conn.execute(sql.as_str()).await?;
                    Ok(())
                })
            })
            .connect(&url)
            .await
            .expect("connect to isolated test schema");

        Self {
            admin_pool,
            pool,
            schema_name,
        }
    }

    async fn cleanup(self) {
        self.pool.close().await;
        let drop_sql = format!("DROP SCHEMA IF EXISTS {} CASCADE", self.schema_name);
        self.admin_pool
            .execute(drop_sql.as_str())
            .await
            .expect("drop isolated test schema");
        self.admin_pool.close().await;
    }
}

const V1_MIGRATIONS: &[Migration] = &[Migration::new(
    1,
    "create widgets",
    "CREATE TABLE widgets (id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name TEXT NOT NULL);",
)];

const V2_MIGRATIONS: &[Migration] = &[
    Migration::new(
        1,
        "create widgets",
        "CREATE TABLE widgets (id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name TEXT NOT NULL);",
    ),
    Migration::new(
        2,
        "add widget description",
        "ALTER TABLE widgets ADD COLUMN description TEXT NOT NULL DEFAULT '';",
    ),
];

const TAMPERED_MIGRATIONS: &[Migration] = &[Migration::new(
    1,
    "create widgets",
    "CREATE TABLE widgets (id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, title TEXT NOT NULL);",
)];

#[tokio::test]
async fn fresh_db_and_idempotent_rerun() {
    let db = TestSchema::create().await;
    let runner = MigrationRunner::new("widgets", "_dreamwebkit_widgets_migrations", V2_MIGRATIONS);

    let pending_before = runner.pending(&db.pool).await.expect("check pending");
    assert_eq!(
        pending_before.len(),
        2,
        "fresh schema should have 2 pending migrations"
    );

    let first_report = runner.migrate(&db.pool).await.expect("first migrate");
    assert_eq!(first_report.module, "widgets");
    assert_eq!(first_report.applied, vec![1, 2]);
    assert_eq!(first_report.applied_count(), 2);
    assert!(!first_report.is_up_to_date());

    let pending_after = runner.pending(&db.pool).await.expect("check pending after");
    assert!(
        pending_after.is_empty(),
        "no migrations should remain pending"
    );

    let second_report = runner.migrate(&db.pool).await.expect("second migrate");
    assert!(
        second_report.is_up_to_date(),
        "second migrate should be a no-op"
    );
    assert_eq!(second_report.applied_count(), 0);

    // Verify table and column created by migrations actually work.
    let inserted_id: i64 = sqlx::query_scalar(
        "INSERT INTO widgets (name, description) VALUES ('bolt', 'steel') RETURNING id",
    )
    .fetch_one(&db.pool)
    .await
    .expect("insert into migrated table");
    assert_eq!(inserted_id, 1);

    db.cleanup().await;
}

#[tokio::test]
async fn partial_applied_runs_only_new_migrations() {
    let db = TestSchema::create().await;
    let runner_v1 =
        MigrationRunner::new("widgets", "_dreamwebkit_widgets_migrations", V1_MIGRATIONS);
    let runner_v2 =
        MigrationRunner::new("widgets", "_dreamwebkit_widgets_migrations", V2_MIGRATIONS);

    let report_v1 = runner_v1.migrate(&db.pool).await.expect("apply v1");
    assert_eq!(report_v1.applied, vec![1]);

    let pending = runner_v2.pending(&db.pool).await.expect("check v2 pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].version, 2);

    let report_v2 = runner_v2.migrate(&db.pool).await.expect("apply v2");
    assert_eq!(report_v2.applied, vec![2]);

    db.cleanup().await;
}

#[tokio::test]
async fn checksum_mismatch_returns_error() {
    let db = TestSchema::create().await;
    let runner_v1 =
        MigrationRunner::new("widgets", "_dreamwebkit_widgets_migrations", V1_MIGRATIONS);
    let tampered = MigrationRunner::new(
        "widgets",
        "_dreamwebkit_widgets_migrations",
        TAMPERED_MIGRATIONS,
    );

    runner_v1.migrate(&db.pool).await.expect("apply initial v1");

    let pending_err = tampered
        .pending(&db.pool)
        .await
        .expect_err("pending should detect tampered checksum");
    assert!(
        matches!(
            pending_err,
            MigrateError::ChecksumMismatch { version: 1, .. }
        ),
        "expected ChecksumMismatch on pending, got {pending_err:?}"
    );

    let migrate_err = tampered
        .migrate(&db.pool)
        .await
        .expect_err("migrate should detect tampered checksum");
    assert!(
        matches!(
            migrate_err,
            MigrateError::ChecksumMismatch { version: 1, .. }
        ),
        "expected ChecksumMismatch on migrate, got {migrate_err:?}"
    );

    db.cleanup().await;
}

#[tokio::test]
async fn coexists_with_consumer_sqlx_migrations_table() {
    let db = TestSchema::create().await;

    // Simulate a host application's own _sqlx_migrations table.
    sqlx::query(
        "CREATE TABLE _sqlx_migrations (
            version BIGINT PRIMARY KEY,
            description TEXT NOT NULL,
            installed_on TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            success BOOLEAN NOT NULL,
            checksum BYTEA NOT NULL,
            execution_time BIGINT NOT NULL
        )",
    )
    .execute(&db.pool)
    .await
    .expect("create consumer _sqlx_migrations");

    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (1, 'consumer init', TRUE, decode('deadbeef', 'hex'), 42)",
    )
    .execute(&db.pool)
    .await
    .expect("insert consumer migration row");

    let runner = MigrationRunner::new("widgets", "_dreamwebkit_widgets_migrations", V1_MIGRATIONS);
    let report = runner
        .migrate(&db.pool)
        .await
        .expect("apply dreamwebkit migration");
    assert_eq!(report.applied, vec![1]);

    // Consumer tracking table remains untouched.
    let consumer_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
        .fetch_one(&db.pool)
        .await
        .expect("count consumer rows");
    assert_eq!(consumer_count, 1);

    db.cleanup().await;
}

#[tokio::test]
async fn rejects_invalid_table_name_and_unordered_versions() {
    let db = TestSchema::create().await;

    let bad_table = MigrationRunner::new("bad", "invalid-table; DROP TABLE users;", V1_MIGRATIONS);
    let err = bad_table
        .migrate(&db.pool)
        .await
        .expect_err("invalid table name must fail");
    assert!(matches!(err, MigrateError::InvalidTableName(_)));

    const UNORDERED: &[Migration] = &[
        Migration::new(2, "second", "SELECT 1;"),
        Migration::new(1, "first", "SELECT 1;"),
    ];
    let bad_order = MigrationRunner::new("bad", "_dreamwebkit_bad_migrations", UNORDERED);
    let order_err = bad_order
        .pending(&db.pool)
        .await
        .expect_err("unordered versions must fail");
    assert!(matches!(
        order_err,
        MigrateError::InvalidMigrationOrder {
            previous: 2,
            current: 1,
            ..
        }
    ));

    db.cleanup().await;
}
