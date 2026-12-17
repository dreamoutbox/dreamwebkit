use std::fmt::Display;
use std::future::Future;

use rdkafka::consumer::{CommitMode, Consumer, StreamConsumer};
use tokio::sync::oneshot;

use crate::error::KafkaError;
use crate::kafka_config::KafkaConfig;
use crate::kafka_consumer_handle::{KafkaConsumerHandle, wait_for_shutdown};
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

    /// Spawns a background task that consumes records until shutdown is requested,
    /// invoking `handler` for each message and synchronously committing the offset
    /// only when `handler` returns `Ok(())`.
    ///
    /// Returns a [`KafkaConsumerHandle`] that can be used for graceful shutdown and
    /// error propagation. Dropping the handle detaches the task without stopping it.
    pub fn run<F, Fut, E>(self, handler: F) -> KafkaConsumerHandle
    where
        F: FnMut(KafkaMessage) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), E>> + Send + 'static,
        E: Display + Send + 'static,
    {
        let (shutdown_tx, shutdown_rx) = oneshot::channel();
        let task = tokio::spawn(async move {
            let result = run_loop(self.inner, shutdown_rx, handler).await;
            if let Err(err) = &result {
                tracing::error!(error = %err, "kafka consumer exited with error");
            }
            result
        });

        KafkaConsumerHandle::new(shutdown_tx, task)
    }
}

async fn run_loop<F, Fut, E>(
    inner: StreamConsumer,
    shutdown_rx: oneshot::Receiver<()>,
    mut handler: F,
) -> Result<(), KafkaError>
where
    F: FnMut(KafkaMessage) -> Fut + Send + 'static,
    Fut: Future<Output = Result<(), E>> + Send + 'static,
    E: Display + Send + 'static,
{
    let mut shutdown_rx = Some(shutdown_rx);

    loop {
        tokio::select! {
            () = wait_for_shutdown(&mut shutdown_rx) => {
                tracing::info!("kafka consumer shutdown requested");
                break;
            }
            recv_result = inner.recv() => {
                let borrowed = recv_result
                    .map_err(|err| KafkaError::Consumer(err.to_string()))?;
                let message = KafkaMessage::from_borrowed(&borrowed);
                let topic = message.topic.clone();
                let partition = message.partition;
                let offset = message.offset;

                handler(message)
                    .await
                    .map_err(|err| KafkaError::Handler(err.to_string()))?;

                inner
                    .commit_message(&borrowed, CommitMode::Sync)
                    .map_err(|err| KafkaError::Consumer(err.to_string()))?;

                tracing::debug!(topic, partition, offset, "committed Kafka offset");
            }
        }
    }

    Ok(())
}
