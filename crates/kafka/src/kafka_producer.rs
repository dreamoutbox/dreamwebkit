use std::time::Duration;

use rdkafka::producer::{FutureProducer, FutureRecord};
use serde::Serialize;

use crate::error::KafkaError;
use crate::kafka_config::KafkaConfig;

const PRODUCER_SEND_TIMEOUT: Duration = Duration::from_secs(10);

/// Asynchronous Kafka producer built on `rdkafka::producer::FutureProducer`.
#[derive(Clone)]
pub struct KafkaProducer {
    inner: FutureProducer,
}

impl KafkaProducer {
    /// Creates a new `KafkaProducer` from the provided `KafkaConfig`.
    pub fn new(config: &KafkaConfig) -> Result<Self, KafkaError> {
        let mut client_config = config.to_client_config()?;
        client_config.set("message.timeout.ms", "10000");
        let inner: FutureProducer = client_config
            .create()
            .map_err(|err| KafkaError::Producer(err.to_string()))?;
        Ok(Self { inner })
    }

    /// Publishes raw `payload` bytes (and optional `key`) to `topic`, returning
    /// the assigned `(partition, offset)` upon broker acknowledgement.
    pub async fn send(
        &self,
        topic: &str,
        key: Option<&[u8]>,
        payload: &[u8],
    ) -> Result<(i32, i64), KafkaError> {
        if topic.trim().is_empty() {
            return Err(KafkaError::Config(
                "topic name must not be empty".to_owned(),
            ));
        }

        let mut record = FutureRecord::to(topic).payload(payload);
        if let Some(key_bytes) = key {
            record = record.key(key_bytes);
        }

        let delivery = self
            .inner
            .send(record, PRODUCER_SEND_TIMEOUT)
            .await
            .map_err(|(err, _)| KafkaError::Producer(err.to_string()))?;

        tracing::debug!(
            topic,
            partition = delivery.partition,
            offset = delivery.offset,
            "published Kafka record"
        );
        Ok((delivery.partition, delivery.offset))
    }

    /// Serializes `value` as JSON and publishes it to `topic` with an optional UTF-8 `key`.
    pub async fn send_json<T: Serialize>(
        &self,
        topic: &str,
        key: Option<&str>,
        value: &T,
    ) -> Result<(i32, i64), KafkaError> {
        let payload = serde_json::to_vec(value).map_err(|err| {
            KafkaError::Serialization(format!("failed to encode JSON payload: {err}"))
        })?;
        self.send(topic, key.map(str::as_bytes), &payload).await
    }
}
