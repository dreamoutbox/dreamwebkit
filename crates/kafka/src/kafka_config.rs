use rdkafka::ClientConfig;

use crate::error::KafkaError;
use crate::kafka_security::KafkaSecurity;

/// Configuration shared across Kafka admin, producer, and consumer clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KafkaConfig {
    brokers: String,
    client_id: Option<String>,
    security: KafkaSecurity,
}

impl KafkaConfig {
    /// Creates a `PLAINTEXT` Kafka configuration for the given comma-separated `brokers` list.
    #[must_use]
    pub fn new(brokers: impl Into<String>) -> Self {
        Self {
            brokers: brokers.into(),
            client_id: None,
            security: KafkaSecurity::Plaintext,
        }
    }

    /// Sets an optional `client.id` reported to Kafka brokers.
    #[must_use]
    pub fn with_client_id(mut self, client_id: impl Into<String>) -> Self {
        self.client_id = Some(client_id.into());
        self
    }

    /// Sets the transport and SASL security configuration.
    #[must_use]
    pub fn with_security(mut self, security: KafkaSecurity) -> Self {
        self.security = security;
        self
    }

    /// Returns the configured comma-separated bootstrap broker list.
    #[must_use]
    pub fn brokers(&self) -> &str {
        &self.brokers
    }

    /// Returns the optional client identifier.
    #[must_use]
    pub fn client_id(&self) -> Option<&str> {
        self.client_id.as_deref()
    }

    /// Returns the configured transport and SASL security mode.
    #[must_use]
    pub fn security(&self) -> &KafkaSecurity {
        &self.security
    }

    /// Builds a validated `rdkafka::ClientConfig` applying shared broker, client ID,
    /// and security settings consistently across admin, producer, and consumer clients.
    pub(crate) fn to_client_config(&self) -> Result<ClientConfig, KafkaError> {
        if self.brokers.trim().is_empty() {
            return Err(KafkaError::Config("brokers must not be empty".to_owned()));
        }

        let mut cfg = ClientConfig::new();
        cfg.set("bootstrap.servers", &self.brokers);

        if let Some(client_id) = &self.client_id {
            if client_id.trim().is_empty() {
                return Err(KafkaError::Config(
                    "client_id must not be empty when specified".to_owned(),
                ));
            }
            cfg.set("client.id", client_id);
        }

        apply_security(&mut cfg, &self.security)?;
        Ok(cfg)
    }
}

fn apply_security(cfg: &mut ClientConfig, security: &KafkaSecurity) -> Result<(), KafkaError> {
    match security {
        KafkaSecurity::Plaintext => {
            cfg.set("security.protocol", "PLAINTEXT");
            Ok(())
        }
        KafkaSecurity::SaslSsl {
            mechanism,
            username,
            password,
            ca_path,
        } => {
            if username.trim().is_empty() {
                return Err(KafkaError::Config(
                    "SASL username must not be empty".to_owned(),
                ));
            }
            if password.is_empty() {
                return Err(KafkaError::Config(
                    "SASL password must not be empty".to_owned(),
                ));
            }
            if !ca_path.is_file() {
                return Err(KafkaError::Config(format!(
                    "Kafka CA certificate file does not exist: {}",
                    ca_path.display()
                )));
            }
            let ca_location = ca_path.to_str().ok_or_else(|| {
                KafkaError::Config("Kafka CA certificate path must be valid UTF-8".to_owned())
            })?;

            cfg.set("security.protocol", "SASL_SSL")
                .set("sasl.mechanism", mechanism.as_kafka_str())
                .set("sasl.username", username)
                .set("sasl.password", password)
                .set("ssl.ca.location", ca_location);
            Ok(())
        }
    }
}
