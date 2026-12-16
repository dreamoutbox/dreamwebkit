use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

use crate::PasswordResetRepository;
use crate::PasswordResetToken;
use crate::UserError;

/// PostgreSQL-backed [`PasswordResetRepository`] operating on `password_reset_tokens`.
#[derive(Debug, Clone)]
pub struct PgPasswordResetRepository {
    pool: PgPool,
}

impl PgPasswordResetRepository {
    /// Creates a new [`PgPasswordResetRepository`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PasswordResetRepository for PgPasswordResetRepository {
    async fn create(
        &self,
        user_id: i64,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<PasswordResetToken, UserError> {
        let row = sqlx::query(
            "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at)
             VALUES ($1, $2, $3)
             RETURNING id, user_id, token_hash, expires_at, used_at, created_at",
        )
        .bind(user_id)
        .bind(token_hash)
        .bind(expires_at)
        .fetch_one(&self.pool)
        .await?;

        token_from_row(&row)
    }

    async fn consume_valid_token(
        &self,
        token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<PasswordResetToken>, UserError> {
        let row = sqlx::query(
            "UPDATE password_reset_tokens
             SET used_at = $2
             WHERE token_hash = $1
               AND used_at IS NULL
               AND expires_at > $2
             RETURNING id, user_id, token_hash, expires_at, used_at, created_at",
        )
        .bind(token_hash)
        .bind(now)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(token_from_row).transpose()
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<PasswordResetToken>, UserError> {
        let row = sqlx::query(
            "SELECT id, user_id, token_hash, expires_at, used_at, created_at
             FROM password_reset_tokens
             WHERE token_hash = $1",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(token_from_row).transpose()
    }

    async fn delete_for_user(&self, user_id: i64) -> Result<u64, UserError> {
        let outcome = sqlx::query("DELETE FROM password_reset_tokens WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(outcome.rows_affected())
    }
}

fn token_from_row(row: &PgRow) -> Result<PasswordResetToken, UserError> {
    Ok(PasswordResetToken {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        token_hash: row.try_get("token_hash")?,
        expires_at: row.try_get("expires_at")?,
        used_at: row.try_get("used_at")?,
        created_at: row.try_get("created_at")?,
    })
}
