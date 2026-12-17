//! Reusable Kafka producer, consumer, and topic admin client built on `rdkafka`.

mod error;
mod kafka_admin;
mod kafka_config;
mod kafka_consumer;
mod kafka_consumer_handle;
#[cfg(test)]
mod kafka_consumer_handle_test;
mod kafka_message;
mod kafka_producer;
mod kafka_security;
mod sasl_mechanism;

pub use error::KafkaError;
pub use kafka_admin::KafkaAdmin;
pub use kafka_config::KafkaConfig;
pub use kafka_consumer::KafkaConsumer;
pub use kafka_consumer_handle::KafkaConsumerHandle;
pub use kafka_message::KafkaMessage;
pub use kafka_producer::KafkaProducer;
pub use kafka_security::KafkaSecurity;
pub use sasl_mechanism::SaslMechanism;
