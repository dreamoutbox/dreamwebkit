use std::fmt;
use std::time::Duration;

/// Configuration for HS256 JWT signing and verification.
#[derive(Clone, PartialEq, Eq)]
pub struct JwtConfig {
    secret: String,
    issuer: String,
    ttl: Duration,
    leeway_seconds: u64,
}

impl JwtConfig {
    /// Creates a [`JwtConfig`] with the given signing `secret`, `issuer`, and token `ttl`.
    #[must_use]
    pub fn new(secret: impl Into<String>, issuer: impl Into<String>, ttl: Duration) -> Self {
        Self {
            secret: secret.into(),
            issuer: issuer.into(),
            ttl,
            leeway_seconds: 0,
        }
    }

    /// Configures clock-skew leeway in seconds applied during `exp` verification.
    #[must_use]
    pub fn with_leeway_seconds(mut self, leeway_seconds: u64) -> Self {
        self.leeway_seconds = leeway_seconds;
        self
    }

    /// Returns the HMAC secret bytes used to sign and verify tokens.
    #[must_use]
    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// Returns the expected JWT `iss` claim.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Returns the lifetime applied to newly signed tokens.
    #[must_use]
    pub const fn ttl(&self) -> Duration {
        self.ttl
    }

    /// Returns the configured expiration leeway in seconds.
    #[must_use]
    pub const fn leeway_seconds(&self) -> u64 {
        self.leeway_seconds
    }
}

impl fmt::Debug for JwtConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("JwtConfig")
            .field("secret", &"[REDACTED]")
            .field("issuer", &self.issuer)
            .field("ttl", &self.ttl)
            .field("leeway_seconds", &self.leeway_seconds)
            .finish()
    }
}
