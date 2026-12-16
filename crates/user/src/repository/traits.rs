use async_trait::async_trait;
use uuid::Uuid;

use crate::NewUser;
use crate::User;
use crate::UserError;

/// Persistence abstraction for storing and querying [`User`] records.
///
/// Implement this trait to back `UserService` with a custom store, or use the
/// built-in `PgUserRepository` (PostgreSQL) or `InMemoryUserRepository` (tests).
#[async_trait]
pub trait UserRepository: Send + Sync {
    /// Persists a new user and returns the created record with assigned `id` and `uuid`.
    ///
    /// Returns [`UserError::EmailAlreadyExists`] if the email is already taken.
    async fn create(&self, new_user: NewUser) -> Result<User, UserError>;

    /// Looks up a user by internal integer primary key.
    async fn find_by_id(&self, id: i64) -> Result<Option<User>, UserError>;

    /// Looks up a user by external UUID.
    async fn find_by_uuid(&self, uuid: Uuid) -> Result<Option<User>, UserError>;

    /// Looks up a user by normalized lowercase email address.
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, UserError>;

    /// Replaces the stored password hash for `user_id` and updates `updated_at`.
    ///
    /// Returns [`UserError::UserNotFound`] if no user has `user_id`.
    async fn update_password(&self, user_id: i64, password_hash: &str) -> Result<(), UserError>;
}
