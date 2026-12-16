use std::time::Duration;

const DEFAULT_RESET_TTL_SECS: u64 = 30 * 60;
const DEFAULT_RESET_SUBJECT: &str = "Reset your password";

/// Configuration for password reset emails and token lifetimes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordResetConfig {
    /// Base URL for the password reset page (for example `"https://app.example.com/reset-password"`).
    pub reset_url_base: String,
    /// Subject line for password reset emails.
    pub subject: String,
    /// Lifetime for newly issued reset tokens (default: 30 minutes).
    pub ttl: Duration,
}

impl PasswordResetConfig {
    /// Creates a [`PasswordResetConfig`] pointing at `reset_url_base` with a 30-minute TTL.
    #[must_use]
    pub fn new(reset_url_base: impl Into<String>) -> Self {
        Self {
            reset_url_base: reset_url_base.into(),
            subject: DEFAULT_RESET_SUBJECT.to_owned(),
            ttl: Duration::from_secs(DEFAULT_RESET_TTL_SECS),
        }
    }

    /// Overrides the email subject line.
    #[must_use]
    pub fn with_subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = subject.into();
        self
    }

    /// Overrides the reset token lifetime.
    #[must_use]
    pub const fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    /// Appends `token=<raw_token>` to `reset_url_base`.
    #[must_use]
    pub fn build_reset_url(&self, raw_token: &str) -> String {
        let separator = if self.reset_url_base.contains('?') {
            '&'
        } else {
            '?'
        };
        format!("{}{separator}token={raw_token}", self.reset_url_base)
    }
}
