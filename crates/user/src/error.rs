use thiserror::Error;

/// Errors produced by the user management, authentication, and reset flows.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum UserError {
    /// Email address failed syntax or length validation.
    #[error("invalid email address: {0}")]
    InvalidEmail(String),

    /// Password failed strength or length policy.
    #[error("password does not meet requirements: {0}")]
    WeakPassword(String),

    /// An account already exists with the normalized email address.
    #[error("an account with this email already exists")]
    EmailAlreadyExists,

    /// Generic authentication failure (intentionally shared by unknown user and wrong password).
    #[error("invalid credentials")]
    InvalidCredentials,

    /// No user exists for the requested identifier.
    #[error("user not found")]
    UserNotFound,

    /// Password hashing or verification failed internally.
    #[error("password hashing error: {0}")]
    PasswordHash(String),

    /// Underlying PostgreSQL failure.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    /// Unexpected internal error (for example a poisoned lock).
    #[error("internal error: {0}")]
    Internal(String),
}
