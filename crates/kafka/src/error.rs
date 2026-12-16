use thiserror::Error;

/// Errors returned when configuring or interacting with Kafka.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum KafkaError {
    /// Invalid Kafka configuration or missing required security settings.
    #[error("invalid Kafka configuration: {0}")]
    Config(String),

    /// Failed to produce or deliver a message to Kafka.
    #[error("Kafka producer error: {0}")]
    Producer(String),

    /// Failed to subscribe, consume, or commit offsets in Kafka.
    #[error("Kafka consumer error: {0}")]
    Consumer(String),

    /// Failed to execute a Kafka cluster or topic administrative operation.
    #[error("Kafka admin error: {0}")]
    Admin(String),

    /// Failed to serialize or deserialize message payload data.
    #[error("Kafka serialization error: {0}")]
    Serialization(String),

    /// Message handler returned an error while processing a consumed record.
    #[error("Kafka message handler error: {0}")]
    Handler(String),
}
