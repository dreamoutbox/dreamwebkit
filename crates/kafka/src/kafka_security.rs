use std::fmt;
use std::path::PathBuf;

use crate::sasl_mechanism::SaslMechanism;

/// Transport and authentication mode for Kafka broker connections.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KafkaSecurity {
    /// Unencrypted, unauthenticated `PLAINTEXT` connection (suitable for local development).
    Plaintext,
    /// TLS-encrypted `SASL_SSL` connection with SASL authentication and CA verification.
    SaslSsl {
        /// SASL authentication mechanism (for example `SCRAM-SHA-512`).
        mechanism: SaslMechanism,
        /// SASL username.
        username: String,
        /// SASL password (redacted in `Debug` output).
        password: String,
        /// Path to the PEM-encoded CA certificate file used to verify the broker.
        ca_path: PathBuf,
    },
}

impl KafkaSecurity {
    /// Creates a `SASL_SSL` security configuration.
    #[must_use]
    pub fn sasl_ssl(
        mechanism: SaslMechanism,
        username: impl Into<String>,
        password: impl Into<String>,
        ca_path: impl Into<PathBuf>,
    ) -> Self {
        Self::SaslSsl {
            mechanism,
            username: username.into(),
            password: password.into(),
            ca_path: ca_path.into(),
        }
    }
}

impl fmt::Debug for KafkaSecurity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plaintext => f.write_str("Plaintext"),
            Self::SaslSsl {
                mechanism,
                username,
                password: _,
                ca_path,
            } => f
                .debug_struct("SaslSsl")
                .field("mechanism", mechanism)
                .field("username", username)
                .field("password", &"[REDACTED]")
                .field("ca_path", ca_path)
                .finish(),
        }
    }
}
