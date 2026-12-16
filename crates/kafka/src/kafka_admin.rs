use std::time::Duration;

use rdkafka::admin::{AdminClient, AdminOptions, NewTopic, TopicReplication};
use rdkafka::client::DefaultClientContext;
use rdkafka::types::RDKafkaErrorCode;

use crate::error::KafkaError;
use crate::kafka_config::KafkaConfig;

const ADMIN_OPERATION_TIMEOUT: Duration = Duration::from_secs(15);

/// Kafka administrative client for idempotent topic management.
pub struct KafkaAdmin {
    inner: AdminClient<DefaultClientContext>,
}

impl KafkaAdmin {
    /// Creates a new `KafkaAdmin` client from the provided `KafkaConfig`.
    pub fn new(config: &KafkaConfig) -> Result<Self, KafkaError> {
        let client_config = config.to_client_config()?;
        let inner: AdminClient<DefaultClientContext> = client_config
            .create()
            .map_err(|err| KafkaError::Admin(err.to_string()))?;
        Ok(Self { inner })
    }

    /// Creates a topic with `partitions` and `replication_factor`, succeeding
    /// idempotently if the topic already exists.
    pub async fn create_topic(
        &self,
        name: &str,
        partitions: i32,
        replication_factor: i32,
    ) -> Result<(), KafkaError> {
        if name.trim().is_empty() {
            return Err(KafkaError::Config(
                "topic name must not be empty".to_owned(),
            ));
        }
        if partitions <= 0 {
            return Err(KafkaError::Config(
                "partitions must be greater than zero".to_owned(),
            ));
        }
        if replication_factor <= 0 {
            return Err(KafkaError::Config(
                "replication_factor must be greater than zero".to_owned(),
            ));
        }

        let topic = NewTopic::new(
            name,
            partitions,
            TopicReplication::Fixed(replication_factor),
        );
        let options = AdminOptions::new()
            .operation_timeout(Some(ADMIN_OPERATION_TIMEOUT))
            .request_timeout(Some(ADMIN_OPERATION_TIMEOUT));
        let results = self
            .inner
            .create_topics(&[topic], &options)
            .await
            .map_err(|err| KafkaError::Admin(err.to_string()))?;

        for result in results {
            match result {
                Ok(created) => {
                    tracing::debug!(topic = created, "created Kafka topic");
                }
                Err((topic_name, RDKafkaErrorCode::TopicAlreadyExists)) => {
                    tracing::debug!(topic = topic_name, "Kafka topic already exists");
                }
                Err((topic_name, code)) => {
                    return Err(KafkaError::Admin(format!(
                        "failed to create topic '{topic_name}': {code}"
                    )));
                }
            }
        }

        Ok(())
    }
}
