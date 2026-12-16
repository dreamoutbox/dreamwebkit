use chrono::{Duration, Utc};
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};

use crate::JwtClaims;
use crate::JwtConfig;
use crate::User;
use crate::UserError;

/// Stateless HS256 JWT signer and verifier.
#[derive(Debug, Clone)]
pub struct JwtService {
    config: JwtConfig,
}

impl JwtService {
    /// Creates a new [`JwtService`] from `config`.
    #[must_use]
    pub fn new(config: JwtConfig) -> Self {
        Self { config }
    }

    /// Returns a reference to the underlying [`JwtConfig`].
    #[must_use]
    pub fn config(&self) -> &JwtConfig {
        &self.config
    }

    /// Signs a JWT for `user` valid for [`JwtConfig::ttl`].
    pub fn sign(&self, user: &User) -> Result<String, UserError> {
        sign_jwt(&self.config, user)
    }

    /// Verifies `token` signature, issuer, and expiration and returns the decoded claims.
    pub fn verify(&self, token: &str) -> Result<JwtClaims, UserError> {
        verify_jwt(&self.config, token)
    }
}

impl From<JwtConfig> for JwtService {
    fn from(config: JwtConfig) -> Self {
        Self::new(config)
    }
}

/// Signs an HS256 JWT for `user` using `config`.
pub fn sign_jwt(config: &JwtConfig, user: &User) -> Result<String, UserError> {
    let ttl_chrono = Duration::from_std(config.ttl())
        .map_err(|err| UserError::InvalidToken(format!("jwt ttl out of range: {err}")))?;
    let now = Utc::now();
    let expires_at = now + ttl_chrono;

    let claims = JwtClaims {
        sub: user.id.to_string(),
        user_id: user.id,
        uuid: user.uuid,
        // Cloning email and issuer to construct owned JWT claims for serialization.
        email: user.email.clone(),
        iss: config.issuer().to_owned(),
        iat: now.timestamp(),
        exp: expires_at.timestamp(),
    };

    let header = Header::new(Algorithm::HS256);
    let key = EncodingKey::from_secret(config.secret().as_bytes());
    jsonwebtoken::encode(&header, &claims, &key)
        .map_err(|err| UserError::InvalidToken(err.to_string()))
}

/// Verifies an HS256 JWT against `config` and returns its [`JwtClaims`].
pub fn verify_jwt(config: &JwtConfig, token: &str) -> Result<JwtClaims, UserError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = config.leeway_seconds();
    validation.set_issuer(&[config.issuer()]);
    validation.set_required_spec_claims(&["exp", "iss", "sub"]);

    let key = DecodingKey::from_secret(config.secret().as_bytes());
    let data = jsonwebtoken::decode::<JwtClaims>(token, &key, &validation).map_err(|err| {
        if matches!(err.kind(), ErrorKind::ExpiredSignature) {
            UserError::TokenExpired
        } else {
            UserError::InvalidToken(err.to_string())
        }
    })?;

    Ok(data.claims)
}
