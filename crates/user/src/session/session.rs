use std::fmt;

use chrono::{DateTime, Utc};

/// Persisted user session record stored in `user_sessions`.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    /// Internal integer primary key (`BIGINT GENERATED ALWAYS AS IDENTITY`).
    pub id: i64,
    /// Foreign key referencing `users(id)`.
    pub user_id: i64,
    /// SHA-256 hex hash of the raw opaque session token.
    pub token_hash: String,
    /// Expiration timestamp after which the session is rejected.
    pub expires_at: DateTime<Utc>,
    /// Timestamp when the session was created.
    pub created_at: DateTime<Utc>,
}

impl fmt::Debug for Session {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Session")
            .field("id", &self.id)
            .field("user_id", &self.user_id)
            .field("token_hash", &"[REDACTED]")
            .field("expires_at", &self.expires_at)
            .field("created_at", &self.created_at)
            .finish()
    }
}
