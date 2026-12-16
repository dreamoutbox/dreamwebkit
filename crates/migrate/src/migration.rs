use sha2::{Digest, Sha256};

/// A single embedded SQL migration belonging to a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migration {
    /// Monotonically increasing migration version identifier.
    pub version: i64,
    /// Short human-readable description stored in the tracking table.
    pub description: &'static str,
    /// SQL statements executed when applying this migration.
    pub sql: &'static str,
}

impl Migration {
    /// Creates a new embedded migration definition.
    #[must_use]
    pub const fn new(version: i64, description: &'static str, sql: &'static str) -> Self {
        Self {
            version,
            description,
            sql,
        }
    }

    /// Computes the lowercase hex SHA-256 checksum of this migration's SQL.
    #[must_use]
    pub fn checksum(&self) -> String {
        let digest = Sha256::digest(self.sql.as_bytes());
        hex::encode(digest)
    }
}
