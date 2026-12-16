use tokio::task;
use uuid::Uuid;

use crate::LoginIdentifier;
use crate::NewUser;
use crate::User;
use crate::UserError;
use crate::UserRepository;
use crate::credential::{
    dummy_verify_password, hash_password, normalize_and_validate_email, validate_password,
    verify_password,
};

/// Core user service providing registration, lookup, and password authentication.
#[derive(Debug, Clone)]
pub struct UserService<R> {
    repository: R,
}

impl<R> UserService<R> {
    /// Creates a new [`UserService`] backed by `repository`.
    #[must_use]
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Returns a reference to the underlying user repository.
    #[must_use]
    pub fn repository(&self) -> &R {
        &self.repository
    }
}

impl<R: UserRepository> UserService<R> {
    /// Validates credentials, hashes the password with Argon2id, and creates a new user.
    pub async fn register(&self, email: &str, password: &str) -> Result<User, UserError> {
        let normalized_email = normalize_and_validate_email(email)?;
        validate_password(password)?;

        let password_owned = password.to_owned();
        let password_hash = task::spawn_blocking(move || hash_password(&password_owned))
            .await
            .map_err(|err| UserError::Internal(format!("password hashing task failed: {err}")))??;

        let user = self
            .repository
            .create(NewUser::new(normalized_email, password_hash))
            .await?;

        tracing::info!(user_id = user.id, user_uuid = %user.uuid, "registered new user");
        Ok(user)
    }

    /// Verifies `password` against the stored hash for a known `user_id`.
    ///
    /// Use this primitive when the caller has already resolved the user via a custom
    /// lookup (for example a username table). Always returns [`UserError::InvalidCredentials`]
    /// if the user does not exist or the password is wrong, running a dummy Argon2id check
    /// on missing users to equalize timing.
    pub async fn authenticate(&self, user_id: i64, password: &str) -> Result<User, UserError> {
        let user = self.repository.find_by_id(user_id).await?;
        verify_optional_user(user, password).await
    }

    /// Looks up a user by `identifier` and verifies `password`.
    ///
    /// Returns [`UserError::InvalidCredentials`] for both unknown accounts and wrong
    /// passwords, running a dummy Argon2id check on missing accounts to avoid user
    /// enumeration and timing side channels.
    pub async fn login(
        &self,
        identifier: LoginIdentifier,
        password: &str,
    ) -> Result<User, UserError> {
        let user = match identifier {
            LoginIdentifier::Email(raw_email) => match normalize_and_validate_email(&raw_email) {
                Ok(normalized) => self.repository.find_by_email(&normalized).await?,
                Err(_) => None,
            },
            LoginIdentifier::Uuid(uuid) => self.repository.find_by_uuid(uuid).await?,
        };

        verify_optional_user(user, password).await
    }

    /// Looks up a user by internal integer primary key.
    pub async fn get_by_id(&self, id: i64) -> Result<Option<User>, UserError> {
        self.repository.find_by_id(id).await
    }

    /// Looks up a user by external UUID.
    pub async fn get_by_uuid(&self, uuid: Uuid) -> Result<Option<User>, UserError> {
        self.repository.find_by_uuid(uuid).await
    }

    /// Looks up a user by email address (case-insensitive).
    pub async fn get_by_email(&self, email: &str) -> Result<Option<User>, UserError> {
        let normalized = email.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            return Ok(None);
        }
        self.repository.find_by_email(&normalized).await
    }
}

async fn verify_optional_user(user: Option<User>, password: &str) -> Result<User, UserError> {
    let password_owned = password.to_owned();
    let Some(user) = user else {
        task::spawn_blocking(move || dummy_verify_password(&password_owned))
            .await
            .map_err(|err| {
                UserError::Internal(format!("dummy password verify task failed: {err}"))
            })?;
        return Err(UserError::InvalidCredentials);
    };

    // Cloning the password hash string so it can move into the blocking verification thread.
    let stored_hash = user.password_hash.clone();
    let is_valid = task::spawn_blocking(move || verify_password(&password_owned, &stored_hash))
        .await
        .map_err(|err| UserError::Internal(format!("password verify task failed: {err}")))??;

    if !is_valid {
        return Err(UserError::InvalidCredentials);
    }

    Ok(user)
}
