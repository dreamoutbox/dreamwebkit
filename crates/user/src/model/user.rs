use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Base user record stored in the `users` table.
///
/// Consumers should extend user data by creating their own tables with a foreign
/// key referencing `users(id)` (an auto-incrementing 64-bit integer primary key).
/// Use [`User::uuid`] when exposing a non-sequential identifier to external clients.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// Internal integer primary key (`BIGINT GENERATED ALWAYS AS IDENTITY`).
    ///
    /// Reference this column from consumer tables via `REFERENCES users(id)`.
    pub id: i64,
    /// Publicly shareable unique identifier (`UUID`).
    pub uuid: Uuid,
    /// Normalized lowercase email address.
    pub email: String,
    /// Argon2id PHC password hash; omitted from serialized output.
    #[serde(skip_serializing, default)]
    pub password_hash: String,
    /// Timestamp when the user was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp when the user was last updated.
    pub updated_at: DateTime<Utc>,
}

impl fmt::Debug for User {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("User")
            .field("id", &self.id)
            .field("uuid", &self.uuid)
            .field("email", &self.email)
            .field("password_hash", &"[REDACTED]")
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}
