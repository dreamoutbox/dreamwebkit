use axum::extract::FromRequestParts;
use http::request::Parts;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::JwtClaims;
use crate::User;
use crate::axum::AuthRejection;

/// Authenticated user identity extracted in Axum route handlers.
///
/// Populated into request extensions by authentication middleware such as
/// [`crate::axum::jwt_auth_middleware`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthUser {
    /// Internal integer `users.id`.
    pub id: i64,
    /// Public external user UUID (`users.uuid`).
    pub uuid: Uuid,
    /// User's normalized email address.
    pub email: String,
}

impl AuthUser {
    /// Constructs an [`AuthUser`] from verified [`JwtClaims`].
    #[must_use]
    pub fn from_claims(claims: JwtClaims) -> Self {
        Self {
            id: claims.user_id,
            uuid: claims.uuid,
            email: claims.email,
        }
    }

    /// Constructs an [`AuthUser`] from a [`User`] record.
    #[must_use]
    pub fn from_user(user: &User) -> Self {
        Self {
            id: user.id,
            uuid: user.uuid,
            // Cloning email to build owned request-extension identity.
            email: user.email.clone(),
        }
    }
}

impl From<JwtClaims> for AuthUser {
    fn from(claims: JwtClaims) -> Self {
        Self::from_claims(claims)
    }
}

impl From<&User> for AuthUser {
    fn from(user: &User) -> Self {
        Self::from_user(user)
    }
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AuthRejection;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<AuthUser>()
            .cloned()
            .ok_or_else(|| AuthRejection::new("missing authenticated user"))
    }
}
