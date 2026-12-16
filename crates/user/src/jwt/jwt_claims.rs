use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Standard JWT claims embedded in tokens signed by [`crate::JwtService`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JwtClaims {
    /// RFC 7519 subject claim: string representation of `users.id`.
    pub sub: String,
    /// Internal integer `users.id`.
    pub user_id: i64,
    /// Public external user UUID (`users.uuid`).
    pub uuid: Uuid,
    /// User's normalized email address.
    pub email: String,
    /// Token issuer matching [`crate::JwtConfig::issuer`].
    pub iss: String,
    /// Issued-at Unix timestamp (seconds).
    pub iat: i64,
    /// Expiration Unix timestamp (seconds).
    pub exp: i64,
}
