use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::NewUser;
use crate::User;
use crate::UserError;
use crate::UserRepository;

const PG_UNIQUE_VIOLATION: &str = "23505";

/// PostgreSQL-backed [`UserRepository`] using `sqlx`.
#[derive(Debug, Clone)]
pub struct PgUserRepository {
    pool: PgPool,
}

impl PgUserRepository {
    /// Wraps an existing PostgreSQL connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Returns a reference to the underlying PostgreSQL pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

#[async_trait]
impl UserRepository for PgUserRepository {
    async fn create(&self, new_user: NewUser) -> Result<User, UserError> {
        let email = new_user.email.trim().to_ascii_lowercase();
        let result = sqlx::query(
            "INSERT INTO users (email, password_hash)
             VALUES ($1, $2)
             RETURNING id, uuid, email, password_hash, created_at, updated_at",
        )
        .bind(&email)
        .bind(&new_user.password_hash)
        .fetch_one(&self.pool)
        .await;

        match result {
            Ok(row) => user_from_row(&row),
            Err(sqlx::Error::Database(db_err))
                if db_err.code().as_deref() == Some(PG_UNIQUE_VIOLATION) =>
            {
                Err(UserError::EmailAlreadyExists)
            }
            Err(err) => Err(UserError::Database(err)),
        }
    }

    async fn find_by_id(&self, id: i64) -> Result<Option<User>, UserError> {
        let row = sqlx::query(
            "SELECT id, uuid, email, password_hash, created_at, updated_at
             FROM users
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(user_from_row).transpose()
    }

    async fn find_by_uuid(&self, uuid: Uuid) -> Result<Option<User>, UserError> {
        let row = sqlx::query(
            "SELECT id, uuid, email, password_hash, created_at, updated_at
             FROM users
             WHERE uuid = $1",
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(user_from_row).transpose()
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<User>, UserError> {
        let normalized = email.trim().to_ascii_lowercase();
        let row = sqlx::query(
            "SELECT id, uuid, email, password_hash, created_at, updated_at
             FROM users
             WHERE LOWER(email) = LOWER($1)",
        )
        .bind(&normalized)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(user_from_row).transpose()
    }

    async fn update_password(&self, user_id: i64, password_hash: &str) -> Result<(), UserError> {
        let outcome = sqlx::query(
            "UPDATE users
             SET password_hash = $1, updated_at = NOW()
             WHERE id = $2",
        )
        .bind(password_hash)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        if outcome.rows_affected() == 0 {
            return Err(UserError::UserNotFound);
        }
        Ok(())
    }
}

fn user_from_row(row: &PgRow) -> Result<User, UserError> {
    let id: i64 = row.try_get("id")?;
    let uuid: Uuid = row.try_get("uuid")?;
    let email: String = row.try_get("email")?;
    let password_hash: String = row.try_get("password_hash")?;
    let created_at: DateTime<Utc> = row.try_get("created_at")?;
    let updated_at: DateTime<Utc> = row.try_get("updated_at")?;

    Ok(User {
        id,
        uuid,
        email,
        password_hash,
        created_at,
        updated_at,
    })
}
