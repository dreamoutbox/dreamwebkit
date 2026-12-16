use std::fmt::Display;
use std::future::Future;

use rdkafka::consumer::{CommitMode, Consumer, StreamConsumer};

use crate::error::KafkaError;
use crate::kafka_config::KafkaConfig;
use crate::kafka_message::KafkaMessage;

/// Asynchronous Kafka consumer with explicit manual offset commits after handler success.
pub struct KafkaConsumer {
    inner: StreamConsumer,
}

impl KafkaConsumer {
    /// Creates a new `KafkaConsumer` belonging to `group_id` with automatic
    /// offset commits disabled (`enable.auto.commit=false`, `enable.auto.offset.store=false`).
    pub fn new(config: &KafkaConfig, group_id: &str) -> Result<Self, KafkaError> {
        if group_id.trim().is_empty() {
            return Err(KafkaError::Config("group_id must not be empty".to_owned()));
        }

        let mut client_config = config.to_client_config()?;
        client_config
            .set("group.id", group_id)
            .set("enable.auto.commit", "false")
            .set("enable.auto.offset.store", "false")
            .set("auto.offset.reset", "earliest");

        let inner: StreamConsumer = client_config
            .create()
            .map_err(|err| KafkaError::Consumer(err.to_string()))?;
        Ok(Self { inner })
    }

    /// Subscribes the consumer to the provided list of topic names.
    pub fn subscribe(&self, topics: &[&str]) -> Result<(), KafkaError> {
        if topics.is_empty() {
            return Err(KafkaError::Config(
                "at least one topic is required to subscribe".to_owned(),
            ));
        }
        if topics.iter().any(|topic| topic.trim().is_empty()) {
            return Err(KafkaError::Config(
                "topic names must not be empty".to_owned(),
            ));
        }

        self.inner
            .subscribe(topics)
            .map_err(|err| KafkaError::Consumer(err.to_string()))
    }

    /// Consumes records until `shutdown` resolves, invoking `handler` for each
    /// message and synchronously committing the offset only when `handler` returns `Ok(())`.
    pub async fn run<F, Fut, E>(
        &self,
        shutdown: impl Future<Output = ()> + Send,
        mut handler: F,
    ) -> Result<(), KafkaError>
    where
        F: FnMut(KafkaMessage) -> Fut + Send,
        Fut: Future<Output = Result<(), E>> + Send,
        E: Display + Send,
    {
        tokio::pin!(shutdown);

        loop {
            tokio::select! {
                () = &mut shutdown => {
                    tracing::info!("kafka consumer shutdown requested");
                    break;
                }
                recv_result = self.inner.recv() => {
                    let borrowed = recv_result
                        .map_err(|err| KafkaError::Consumer(err.to_string()))?;
                    let message = KafkaMessage::from_borrowed(&borrowed);
                    let topic = message.topic.clone();
                    let partition = message.partition;
                    let offset = message.offset;

                    handler(message)
                        .await
                        .map_err(|err| KafkaError::Handler(err.to_string()))?;

                    self.inner
                        .commit_message(&borrowed, CommitMode::Sync)
                        .map_err(|err| KafkaError::Consumer(err.to_string()))?;

                    tracing::debug!(topic, partition, offset, "committed Kafka offset");
                }
            }
        }

        Ok(())
    }
}
