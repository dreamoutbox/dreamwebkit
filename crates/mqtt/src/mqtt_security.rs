use std::path::PathBuf;

/// Transport security mode for MQTT broker connections.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MqttSecurity {
    /// Unencrypted TCP connection (suitable for local development).
    #[default]
    Plaintext,
    /// TLS-encrypted connection verifying the broker against a PEM CA certificate.
    Tls {
        /// Path to the PEM-encoded CA certificate file used to verify the broker.
        ca_path: PathBuf,
    },
}

impl MqttSecurity {
    /// Creates a TLS transport security configuration using the given CA certificate path.
    #[must_use]
    pub fn tls(ca_path: impl Into<PathBuf>) -> Self {
        Self::Tls {
            ca_path: ca_path.into(),
        }
    }
}
