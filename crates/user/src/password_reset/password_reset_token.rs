use std::fmt;

use chrono::{DateTime, Utc};

/// Persisted single-use password reset token stored in `password_reset_tokens`.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordResetToken {
    /// Internal integer primary key (`BIGINT GENERATED ALWAYS AS IDENTITY`).
    pub id: i64,
    /// Foreign key referencing `users(id)`.
    pub user_id: i64,
    /// SHA-256 hex digest of the raw reset token emailed to the user.
    pub token_hash: String,
    /// Timestamp after which the token can no longer be used.
    pub expires_at: DateTime<Utc>,
    /// Timestamp when the token was consumed, or `None` if unused.
    pub used_at: Option<DateTime<Utc>>,
    /// Timestamp when the token was created.
    pub created_at: DateTime<Utc>,
}

impl fmt::Debug for PasswordResetToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PasswordResetToken")
            .field("id", &self.id)
            .field("user_id", &self.user_id)
            .field("token_hash", &"[REDACTED]")
            .field("expires_at", &self.expires_at)
            .field("used_at", &self.used_at)
            .field("created_at", &self.created_at)
            .finish()
    }
}
