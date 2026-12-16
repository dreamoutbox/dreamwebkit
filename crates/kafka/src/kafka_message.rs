use std::str;

use rdkafka::message::{BorrowedMessage, Message};
use serde::de::DeserializeOwned;

use crate::error::KafkaError;

/// Owned representation of a consumed Kafka record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KafkaMessage {
    /// Topic the record was consumed from.
    pub topic: String,
    /// Partition number within the topic.
    pub partition: i32,
    /// Offset of the record within the partition.
    pub offset: i64,
    /// Optional raw record key bytes.
    pub key: Option<Vec<u8>>,
    /// Raw record payload bytes.
    pub payload: Vec<u8>,
    /// Record timestamp in milliseconds since the Unix epoch, if available.
    pub timestamp_ms: Option<i64>,
}

impl KafkaMessage {
    /// Decodes the message payload as a UTF-8 string slice.
    pub fn payload_str(&self) -> Result<&str, KafkaError> {
        str::from_utf8(&self.payload)
            .map_err(|err| KafkaError::Serialization(format!("invalid UTF-8 payload: {err}")))
    }

    /// Deserializes the message payload from JSON into `T`.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, KafkaError> {
        serde_json::from_slice(&self.payload).map_err(|err| {
            KafkaError::Serialization(format!("failed to decode JSON payload: {err}"))
        })
    }

    pub(crate) fn from_borrowed(borrowed: &BorrowedMessage<'_>) -> Self {
        Self {
            topic: borrowed.topic().to_owned(),
            partition: borrowed.partition(),
            offset: borrowed.offset(),
            key: borrowed.key().map(<[u8]>::to_vec),
            payload: borrowed.payload().map(<[u8]>::to_vec).unwrap_or_default(),
            timestamp_ms: borrowed.timestamp().to_millis(),
        }
    }
}
