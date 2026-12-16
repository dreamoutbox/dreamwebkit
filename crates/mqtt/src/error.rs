use std::io;

use thiserror::Error;

/// Errors returned when configuring or interacting with an MQTT broker.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum MqttError {
    /// Invalid MQTT configuration or missing required security settings.
    #[error("invalid MQTT configuration: {0}")]
    Config(String),

    /// Failed to establish or maintain an MQTT broker connection.
    #[error("MQTT connection error: {0}")]
    Connection(String),

    /// Failed to publish a message to the MQTT broker.
    #[error("MQTT publish error: {0}")]
    Publish(String),

    /// Failed to subscribe to or receive messages from MQTT topics.
    #[error("MQTT subscribe error: {0}")]
    Subscribe(String),

    /// Failed to serialize or deserialize message payload data.
    #[error("MQTT serialization error: {0}")]
    Serialization(String),

    /// Message handler returned an error while processing a received message.
    #[error("MQTT message handler error: {0}")]
    Handler(String),

    /// Underlying I/O error (for example reading a TLS CA certificate file).
    #[error("MQTT I/O error: {0}")]
    Io(#[from] io::Error),
}
