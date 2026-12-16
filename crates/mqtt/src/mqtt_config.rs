use std::fs;
use std::time::Duration;

use rumqttc::{MqttOptions, Transport};

use crate::error::MqttError;
use crate::mqtt_credentials::MqttCredentials;
use crate::mqtt_security::MqttSecurity;

const DEFAULT_KEEP_ALIVE: Duration = Duration::from_secs(30);
pub(crate) const INITIAL_RECONNECT_BACKOFF: Duration = Duration::from_millis(100);
const MAX_RECONNECT_BACKOFF: Duration = Duration::from_secs(5);

/// Configuration shared across MQTT publisher and subscriber clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MqttConfig {
    host: String,
    port: u16,
    client_id: String,
    keep_alive: Duration,
    security: MqttSecurity,
    credentials: Option<MqttCredentials>,
}

impl MqttConfig {
    /// Creates a plaintext MQTT configuration for `host`, `port`, and `client_id`
    /// with a 30-second keep-alive interval.
    #[must_use]
    pub fn new(host: impl Into<String>, port: u16, client_id: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port,
            client_id: client_id.into(),
            keep_alive: DEFAULT_KEEP_ALIVE,
            security: MqttSecurity::Plaintext,
            credentials: None,
        }
    }

    /// Sets the MQTT keep-alive ping interval.
    #[must_use]
    pub fn with_keep_alive(mut self, keep_alive: Duration) -> Self {
        self.keep_alive = keep_alive;
        self
    }

    /// Sets the transport security mode (`Plaintext` or `Tls`).
    #[must_use]
    pub fn with_security(mut self, security: MqttSecurity) -> Self {
        self.security = security;
        self
    }

    /// Sets optional username and password credentials for broker authentication.
    #[must_use]
    pub fn with_credentials(mut self, credentials: MqttCredentials) -> Self {
        self.credentials = Some(credentials);
        self
    }

    /// Returns the configured broker hostname or IP address.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Returns the configured broker TCP port.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the configured MQTT client identifier.
    #[must_use]
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// Returns the configured keep-alive interval.
    #[must_use]
    pub fn keep_alive(&self) -> Duration {
        self.keep_alive
    }

    /// Returns the configured transport security mode.
    #[must_use]
    pub fn security(&self) -> &MqttSecurity {
        &self.security
    }

    /// Returns the optional broker credentials.
    #[must_use]
    pub fn credentials(&self) -> Option<&MqttCredentials> {
        self.credentials.as_ref()
    }

    /// Builds validated `rumqttc::MqttOptions` so publisher and subscriber share
    /// identical validation, credential, and TLS configuration logic.
    pub(crate) fn to_mqtt_options(&self) -> Result<MqttOptions, MqttError> {
        if self.host.trim().is_empty() {
            return Err(MqttError::Config("host must not be empty".to_owned()));
        }
        if self.port == 0 {
            return Err(MqttError::Config("port must be greater than 0".to_owned()));
        }
        if self.client_id.trim().is_empty() {
            return Err(MqttError::Config("client_id must not be empty".to_owned()));
        }

        let mut options = MqttOptions::new(&self.client_id, &self.host, self.port);
        options.set_keep_alive(self.keep_alive);
        options.set_clean_session(true);

        if let Some(credentials) = &self.credentials {
            if credentials.username.trim().is_empty() {
                return Err(MqttError::Config(
                    "MQTT username must not be empty when credentials are provided".to_owned(),
                ));
            }
            if credentials.password.is_empty() {
                return Err(MqttError::Config(
                    "MQTT password must not be empty when credentials are provided".to_owned(),
                ));
            }
            options.set_credentials(&credentials.username, &credentials.password);
        }

        apply_security(&mut options, &self.security)?;
        Ok(options)
    }
}

fn apply_security(options: &mut MqttOptions, security: &MqttSecurity) -> Result<(), MqttError> {
    match security {
        MqttSecurity::Plaintext => {
            options.set_transport(Transport::Tcp);
            Ok(())
        }
        MqttSecurity::Tls { ca_path } => {
            if !ca_path.is_file() {
                return Err(MqttError::Config(format!(
                    "MQTT CA certificate file does not exist: {}",
                    ca_path.display()
                )));
            }
            let ca_bytes = fs::read(ca_path)?;
            if ca_bytes.is_empty() {
                return Err(MqttError::Config(format!(
                    "MQTT CA certificate file is empty: {}",
                    ca_path.display()
                )));
            }

            // Workspace TLS crates standardize on ring rather than aws-lc-rs; ignore Err if already installed.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            options.set_transport(Transport::tls(ca_bytes, None, None));
            Ok(())
        }
    }
}

pub(crate) fn next_reconnect_backoff(current: Duration) -> Duration {
    current.saturating_mul(2).min(MAX_RECONNECT_BACKOFF)
}
