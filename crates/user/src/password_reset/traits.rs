use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::PasswordResetToken;
use crate::UserError;

/// Persistence abstraction for single-use password reset tokens.
#[async_trait]
pub trait PasswordResetRepository: Send + Sync {
    /// Persists a newly generated reset token hash for `user_id`.
    async fn create(
        &self,
        user_id: i64,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<PasswordResetToken, UserError>;

    /// Atomically marks an unused, unexpired token as used and returns it.
    ///
    /// Returns `Ok(None)` if the token does not exist, has already been used, or is expired.
    async fn consume_valid_token(
        &self,
        token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<PasswordResetToken>, UserError>;

    /// Looks up a token record by `token_hash` regardless of usage/expiry status.
    async fn find_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<PasswordResetToken>, UserError>;

    /// Deletes all reset tokens belonging to `user_id`.
    async fn delete_for_user(&self, user_id: i64) -> Result<u64, UserError>;
}
