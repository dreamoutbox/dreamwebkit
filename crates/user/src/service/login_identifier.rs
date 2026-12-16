use uuid::Uuid;

/// Identifier used to locate an account during [`crate::UserService::login`].
///
/// Marked `#[non_exhaustive]` so additional lookup strategies (such as username)
/// can be added without breaking existing callers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoginIdentifier {
    /// Look up the user by email address (case-insensitive).
    Email(String),
    /// Look up the user by external UUID.
    Uuid(Uuid),
}

impl LoginIdentifier {
    /// Creates an [`LoginIdentifier::Email`] variant from a string slice or owned string.
    #[must_use]
    pub fn email(email: impl Into<String>) -> Self {
        Self::Email(email.into())
    }

    /// Creates a [`LoginIdentifier::Uuid`] variant.
    #[must_use]
    pub const fn uuid(uuid: Uuid) -> Self {
        Self::Uuid(uuid)
    }
}
