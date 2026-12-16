use rumqttc::QoS;

/// MQTT quality-of-service delivery guarantee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MqttQos {
    /// Fire-and-forget delivery (`QoS 0`).
    AtMostOnce,
    /// Acknowledged delivery (`QoS 1`, default).
    #[default]
    AtLeastOnce,
    /// Four-way handshake exactly-once delivery (`QoS 2`).
    ExactlyOnce,
}

impl MqttQos {
    pub(crate) fn to_rumqttc(self) -> QoS {
        match self {
            Self::AtMostOnce => QoS::AtMostOnce,
            Self::AtLeastOnce => QoS::AtLeastOnce,
            Self::ExactlyOnce => QoS::ExactlyOnce,
        }
    }

    pub(crate) fn from_rumqttc(qos: QoS) -> Self {
        match qos {
            QoS::AtMostOnce => Self::AtMostOnce,
            QoS::AtLeastOnce => Self::AtLeastOnce,
            QoS::ExactlyOnce => Self::ExactlyOnce,
        }
    }
}
