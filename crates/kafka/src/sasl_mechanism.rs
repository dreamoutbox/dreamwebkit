/// Supported SASL authentication mechanisms for Kafka connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SaslMechanism {
    /// SCRAM-SHA-512 challenge-response authentication.
    ScramSha512,
}

impl SaslMechanism {
    /// Returns the `librdkafka` `sasl.mechanism` configuration value.
    #[must_use]
    pub const fn as_kafka_str(self) -> &'static str {
        match self {
            Self::ScramSha512 => "SCRAM-SHA-512",
        }
    }
}
