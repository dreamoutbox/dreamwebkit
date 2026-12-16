use std::fmt;

/// Input payload required to persist a new user record.
#[derive(Clone, PartialEq, Eq)]
pub struct NewUser {
    /// Already-normalized lowercase email address.
    pub email: String,
    /// Argon2id PHC password hash.
    pub password_hash: String,
}

impl NewUser {
    /// Constructs a [`NewUser`] from a normalized email and hashed password.
    #[must_use]
    pub fn new(email: String, password_hash: String) -> Self {
        Self {
            email,
            password_hash,
        }
    }
}

impl fmt::Debug for NewUser {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewUser")
            .field("email", &self.email)
            .field("password_hash", &"[REDACTED]")
            .finish()
    }
}
