use thiserror::Error;

/// Errors returned while inspecting or applying database migrations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum MigrateError {
    /// Underlying PostgreSQL query or connection failure.
    #[error("database error during migration: {0}")]
    Database(#[from] sqlx::Error),

    /// An already-applied migration no longer matches its recorded SHA-256 checksum.
    #[error(
        "migration checksum mismatch for module '{module}' version {version} ({description}): \
         expected {expected}, got {actual}"
    )]
    ChecksumMismatch {
        module: String,
        version: i64,
        description: String,
        expected: String,
        actual: String,
    },

    /// Tracking table name failed identifier validation.
    #[error("invalid migration tracking table name: '{0}'")]
    InvalidTableName(String),

    /// Migration versions were not strictly ascending.
    #[error(
        "migrations for module '{module}' must have strictly ascending versions \
         (got {current} after {previous})"
    )]
    InvalidMigrationOrder {
        module: String,
        previous: i64,
        current: i64,
    },
}
