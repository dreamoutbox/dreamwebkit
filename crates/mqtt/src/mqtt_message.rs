use std::str;

use rumqttc::Publish;
use serde::de::DeserializeOwned;

use crate::error::MqttError;
use crate::mqtt_qos::MqttQos;

/// Owned representation of a received MQTT publish message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MqttMessage {
    /// Topic the message was published to.
    pub topic: String,
    /// Raw message payload bytes.
    pub payload: Vec<u8>,
    /// Quality-of-service level of the received message.
    pub qos: MqttQos,
    /// Whether the broker marked this message as retained.
    pub retain: bool,
}

impl MqttMessage {
    /// Decodes the message payload as a UTF-8 string slice.
    pub fn payload_str(&self) -> Result<&str, MqttError> {
        str::from_utf8(&self.payload)
            .map_err(|err| MqttError::Serialization(format!("invalid UTF-8 payload: {err}")))
    }

    /// Deserializes the message payload from JSON into `T`.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, MqttError> {
        serde_json::from_slice(&self.payload).map_err(|err| {
            MqttError::Serialization(format!("failed to decode JSON payload: {err}"))
        })
    }

    pub(crate) fn from_publish(publish: &Publish) -> Self {
        Self {
            topic: publish.topic.clone(),
            payload: publish.payload.to_vec(),
            qos: MqttQos::from_rumqttc(publish.qos),
            retain: publish.retain,
        }
    }
}
