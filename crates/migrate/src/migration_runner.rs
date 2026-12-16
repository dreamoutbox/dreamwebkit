use std::collections::HashMap;

use sha2::{Digest, Sha256};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::MigrateError;
use crate::Migration;
use crate::MigrationReport;

/// Runs embedded SQL migrations for a module using a dedicated tracking table.
///
/// Using a per-module tracking table (for example `_dreamwebkit_user_migrations`)
/// prevents collisions with the host application's own `_sqlx_migrations` table.
#[derive(Debug, Clone, Copy)]
pub struct MigrationRunner {
    module_name: &'static str,
    table_name: &'static str,
    migrations: &'static [Migration],
}

impl MigrationRunner {
    /// Creates a runner for `module_name` backed by `table_name`.
    #[must_use]
    pub const fn new(
        module_name: &'static str,
        table_name: &'static str,
        migrations: &'static [Migration],
    ) -> Self {
        Self {
            module_name,
            table_name,
            migrations,
        }
    }

    /// Returns the name of the PostgreSQL tracking table used by this runner.
    #[must_use]
    pub const fn table_name(&self) -> &'static str {
        self.table_name
    }

    /// Returns migrations that have not yet been applied without modifying the database.
    ///
    /// Validates SHA-256 checksums for all already-applied migrations.
    pub async fn pending(&self, pool: &PgPool) -> Result<Vec<Migration>, MigrateError> {
        self.validate()?;

        let exists: Option<String> = sqlx::query_scalar("SELECT to_regclass($1)::text")
            .bind(self.table_name)
            .fetch_one(pool)
            .await?;

        if exists.is_none() {
            return Ok(self.migrations.to_vec());
        }

        let applied = self.fetch_applied_from_pool(pool).await?;
        self.verify_checksums(&applied)?;

        let pending = self
            .migrations
            .iter()
            .copied()
            .filter(|migration| !applied.contains_key(&migration.version))
            .collect();

        Ok(pending)
    }

    /// Ensures the tracking table exists, validates checksums, and applies all pending
    /// migrations inside a transaction guarded by a PostgreSQL advisory lock.
    pub async fn migrate(&self, pool: &PgPool) -> Result<MigrationReport, MigrateError> {
        self.validate()?;

        let mut tx = pool.begin().await?;
        let lock_key = advisory_lock_key(self.table_name);
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(lock_key)
            .execute(&mut *tx)
            .await?;

        self.ensure_tracking_table(&mut tx).await?;
        let applied = self.fetch_applied_from_tx(&mut tx).await?;
        self.verify_checksums(&applied)?;

        let mut newly_applied = Vec::new();
        for migration in self.migrations {
            if applied.contains_key(&migration.version) {
                continue;
            }

            tracing::info!(
                module = self.module_name,
                version = migration.version,
                description = migration.description,
                "applying dreamwebkit migration"
            );

            sqlx::raw_sql(migration.sql).execute(&mut *tx).await?;

            let insert_sql = format!(
                "INSERT INTO {} (version, description, checksum) VALUES ($1, $2, $3)",
                self.table_name
            );
            sqlx::query(&insert_sql)
                .bind(migration.version)
                .bind(migration.description)
                .bind(migration.checksum())
                .execute(&mut *tx)
                .await?;

            newly_applied.push(migration.version);
        }

        tx.commit().await?;

        Ok(MigrationReport {
            module: self.module_name.to_owned(),
            applied: newly_applied,
        })
    }

    fn validate(&self) -> Result<(), MigrateError> {
        if !is_valid_identifier(self.table_name) {
            return Err(MigrateError::InvalidTableName(self.table_name.to_owned()));
        }

        let mut previous: Option<i64> = None;
        for migration in self.migrations {
            if let Some(prev) = previous
                && migration.version <= prev
            {
                return Err(MigrateError::InvalidMigrationOrder {
                    module: self.module_name.to_owned(),
                    previous: prev,
                    current: migration.version,
                });
            }
            previous = Some(migration.version);
        }

        Ok(())
    }

    async fn ensure_tracking_table(
        &self,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<(), MigrateError> {
        let create_sql = format!(
            "CREATE TABLE IF NOT EXISTS {} (
                version BIGINT PRIMARY KEY,
                description TEXT NOT NULL,
                checksum TEXT NOT NULL,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
            self.table_name
        );
        sqlx::query(&create_sql).execute(&mut **tx).await?;
        Ok(())
    }

    async fn fetch_applied_from_pool(
        &self,
        pool: &PgPool,
    ) -> Result<HashMap<i64, String>, MigrateError> {
        let query = format!("SELECT version, checksum FROM {}", self.table_name);
        let rows = sqlx::query(&query).fetch_all(pool).await?;
        extract_applied_map(&rows)
    }

    async fn fetch_applied_from_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
    ) -> Result<HashMap<i64, String>, MigrateError> {
        let query = format!("SELECT version, checksum FROM {}", self.table_name);
        let rows = sqlx::query(&query).fetch_all(&mut **tx).await?;
        extract_applied_map(&rows)
    }

    fn verify_checksums(&self, applied: &HashMap<i64, String>) -> Result<(), MigrateError> {
        for migration in self.migrations {
            let Some(recorded_checksum) = applied.get(&migration.version) else {
                continue;
            };
            let current_checksum = migration.checksum();
            if recorded_checksum != &current_checksum {
                return Err(MigrateError::ChecksumMismatch {
                    module: self.module_name.to_owned(),
                    version: migration.version,
                    description: migration.description.to_owned(),
                    // Cloning the stored checksum to populate the owned error variant.
                    expected: recorded_checksum.clone(),
                    actual: current_checksum,
                });
            }
        }
        Ok(())
    }
}

fn extract_applied_map(rows: &[PgRow]) -> Result<HashMap<i64, String>, MigrateError> {
    let mut map = HashMap::with_capacity(rows.len());
    for row in rows {
        let version: i64 = row.try_get("version")?;
        let checksum: String = row.try_get("checksum")?;
        map.insert(version, checksum);
    }
    Ok(map)
}

fn is_valid_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn advisory_lock_key(table_name: &str) -> i64 {
    let digest = Sha256::digest(table_name.as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    i64::from_be_bytes(bytes)
}
