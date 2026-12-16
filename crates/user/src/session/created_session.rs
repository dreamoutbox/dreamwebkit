use std::fmt;

use crate::Session;

/// Result returned when creating a new session, bundling the persisted record
/// and the raw token that must be placed into the client's cookie.
#[derive(Clone, PartialEq, Eq)]
pub struct CreatedSession {
    /// Persisted session metadata (contains only the hashed token).
    pub session: Session,
    /// Unhashed opaque token to send to the client once in `Set-Cookie`.
    pub raw_token: String,
}

impl fmt::Debug for CreatedSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CreatedSession")
            .field("session", &self.session)
            .field("raw_token", &"[REDACTED]")
            .finish()
    }
}
