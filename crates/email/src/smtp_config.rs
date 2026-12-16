use std::fmt;

use crate::SmtpTlsMode;

/// Configuration for [`crate::SmtpEmailSender`].
#[derive(Clone, PartialEq, Eq)]
pub struct SmtpConfig {
    /// SMTP server hostname (for example `"smtp.example.com"` or `"localhost"`).
    pub host: String,
    /// SMTP server port (typically 587 for STARTTLS, 465 for implicit TLS, 1025 for dev).
    pub port: u16,
    /// Sender address placed in the `From` header.
    pub from: String,
    /// Optional SMTP authentication username.
    pub username: Option<String>,
    /// Optional SMTP authentication password.
    pub password: Option<String>,
    /// TLS transport security mode.
    pub tls: SmtpTlsMode,
}

impl SmtpConfig {
    /// Creates an [`SmtpConfig`] targeting `host:port` with `from` and STARTTLS enabled.
    #[must_use]
    pub fn new(host: impl Into<String>, port: u16, from: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port,
            from: from.into(),
            username: None,
            password: None,
            tls: SmtpTlsMode::StartTls,
        }
    }

    /// Configures SMTP authentication credentials.
    #[must_use]
    pub fn with_credentials(
        mut self,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        self.username = Some(username.into());
        self.password = Some(password.into());
        self
    }

    /// Sets the TLS mode used when connecting to the SMTP relay.
    #[must_use]
    pub const fn with_tls(mut self, tls: SmtpTlsMode) -> Self {
        self.tls = tls;
        self
    }
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("from", &self.from)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .field("tls", &self.tls)
            .finish()
    }
}
