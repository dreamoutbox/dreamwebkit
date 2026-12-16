use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::Session;
use crate::UserError;

/// Persistence abstraction for storing and revoking user sessions.
#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// Persists a new session for `user_id` identified by `token_hash`.
    async fn create(
        &self,
        user_id: i64,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<Session, UserError>;

    /// Looks up a session by its SHA-256 `token_hash`.
    async fn find_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>, UserError>;

    /// Deletes a single session matching `token_hash` (idempotent if already absent).
    async fn delete_by_token_hash(&self, token_hash: &str) -> Result<(), UserError>;

    /// Deletes all sessions belonging to `user_id`, returning how many were removed.
    async fn delete_all_for_user(&self, user_id: i64) -> Result<u64, UserError>;

    /// Purges sessions whose `expires_at <= now`, returning how many were removed.
    async fn delete_expired(&self, now: DateTime<Utc>) -> Result<u64, UserError>;
}
