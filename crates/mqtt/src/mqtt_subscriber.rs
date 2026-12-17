use std::fmt::Display;
use std::future::Future;

use rumqttc::{
    AsyncClient, ConnectionError, Event, EventLoop, Packet, SubscribeFilter, SubscribeReasonCode,
};
use tokio::sync::oneshot;
use tokio::time;

use crate::error::MqttError;
use crate::mqtt_config::{INITIAL_RECONNECT_BACKOFF, MqttConfig, next_reconnect_backoff};
use crate::mqtt_message::MqttMessage;
use crate::mqtt_qos::MqttQos;
use crate::mqtt_subscriber_handle::{MqttSubscriberHandle, wait_for_shutdown};

const EVENTLOOP_CAPACITY: usize = 100;

/// Asynchronous MQTT subscriber that resubscribes on reconnect and dispatches incoming messages.
#[derive(Debug)]
pub struct MqttSubscriber {
    config: MqttConfig,
}

impl MqttSubscriber {
    /// Creates a new `MqttSubscriber` after validating the provided `MqttConfig`.
    pub fn new(config: &MqttConfig) -> Result<Self, MqttError> {
        config.to_mqtt_options()?;
        Ok(Self {
            config: config.clone(),
        })
    }

    /// Spawns a background task that subscribes to `topics` at `qos` and invokes `handler`
    /// for each incoming [`MqttMessage`] until shutdown is requested.
    ///
    /// Automatically subscribes (and resubscribes on reconnect) upon every `ConnAck` and applies
    /// bounded backoff on transient network errors. Returns an [`MqttSubscriberHandle`] for
    /// graceful shutdown and error propagation; dropping the handle detaches the task.
    pub fn run<F, Fut, E>(
        self,
        topics: &[&str],
        qos: MqttQos,
        handler: F,
    ) -> Result<MqttSubscriberHandle, MqttError>
    where
        F: FnMut(MqttMessage) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), E>> + Send + 'static,
        E: Display + Send + 'static,
    {
        self.spawn_inner(topics, qos, None, handler)
    }

    /// Same as [`MqttSubscriber::run`], additionally signaling `ready_tx` once the broker
    /// confirms the initial subscription (`SubAck`).
    pub fn run_with_ready<F, Fut, E>(
        self,
        topics: &[&str],
        qos: MqttQos,
        ready_tx: oneshot::Sender<()>,
        handler: F,
    ) -> Result<MqttSubscriberHandle, MqttError>
    where
        F: FnMut(MqttMessage) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), E>> + Send + 'static,
        E: Display + Send + 'static,
    {
        self.spawn_inner(topics, qos, Some(ready_tx), handler)
    }

    fn spawn_inner<F, Fut, E>(
        self,
        topics: &[&str],
        qos: MqttQos,
        ready_tx: Option<oneshot::Sender<()>>,
        handler: F,
    ) -> Result<MqttSubscriberHandle, MqttError>
    where
        F: FnMut(MqttMessage) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), E>> + Send + 'static,
        E: Display + Send + 'static,
    {
        let filters = build_subscribe_filters(topics, qos)?;
        let options = self.config.to_mqtt_options()?;
        let (client, eventloop) = AsyncClient::new(options, EVENTLOOP_CAPACITY);
        let (shutdown_tx, shutdown_rx) = oneshot::channel();

        let task = tokio::spawn(async move {
            let result = run_loop(client, eventloop, filters, ready_tx, shutdown_rx, handler).await;
            if let Err(err) = &result {
                tracing::error!(error = %err, "MQTT subscriber exited with error");
            }
            result
        });

        Ok(MqttSubscriberHandle::new(shutdown_tx, task))
    }
}

async fn run_loop<F, Fut, E>(
    client: AsyncClient,
    mut eventloop: EventLoop,
    filters: Vec<SubscribeFilter>,
    mut ready_tx: Option<oneshot::Sender<()>>,
    shutdown_rx: oneshot::Receiver<()>,
    mut handler: F,
) -> Result<(), MqttError>
where
    F: FnMut(MqttMessage) -> Fut + Send + 'static,
    Fut: Future<Output = Result<(), E>> + Send + 'static,
    E: Display + Send + 'static,
{
    let mut backoff = INITIAL_RECONNECT_BACKOFF;
    let mut shutdown_rx = Some(shutdown_rx);

    loop {
        tokio::select! {
            () = wait_for_shutdown(&mut shutdown_rx) => {
                tracing::info!("MQTT subscriber shutdown requested");
                // Best-effort disconnect on shutdown; ignore error if already closed.
                let _ = client.disconnect().await;
                break;
            }
            poll_result = eventloop.poll() => {
                match poll_result {
                    Ok(Event::Incoming(Packet::ConnAck(_))) => {
                        backoff = INITIAL_RECONNECT_BACKOFF;
                        client
                            .subscribe_many(filters.clone())
                            .await
                            .map_err(|err| MqttError::Subscribe(err.to_string()))?;
                    }
                    Ok(Event::Incoming(Packet::SubAck(suback))) => {
                        if suback
                            .return_codes
                            .iter()
                            .any(|code| matches!(code, SubscribeReasonCode::Failure))
                        {
                            return Err(MqttError::Subscribe(
                                "broker rejected one or more topic subscriptions".to_owned(),
                            ));
                        }
                        if let Some(tx) = ready_tx.take() {
                            // Ignore send error if caller dropped the readiness receiver.
                            let _ = tx.send(());
                        }
                    }
                    Ok(Event::Incoming(Packet::Publish(publish))) => {
                        let message = MqttMessage::from_publish(&publish);
                        handler(message)
                            .await
                            .map_err(|err| MqttError::Handler(err.to_string()))?;
                    }
                    Ok(_) => {
                        backoff = INITIAL_RECONNECT_BACKOFF;
                    }
                    Err(ConnectionError::ConnectionRefused(code)) => {
                        return Err(MqttError::Connection(format!(
                            "broker refused connection: {code:?}"
                        )));
                    }
                    Err(ConnectionError::Tls(err)) => {
                        return Err(MqttError::Connection(format!("TLS error: {err}")));
                    }
                    Err(ConnectionError::RequestsDone) => {
                        break;
                    }
                    Err(err) => {
                        tracing::warn!(
                            error = %err,
                            delay_ms = backoff.as_millis(),
                            "MQTT subscriber connection error; reconnecting"
                        );
                        tokio::select! {
                            () = wait_for_shutdown(&mut shutdown_rx) => {
                                tracing::info!("MQTT subscriber shutdown requested during backoff");
                                break;
                            }
                            () = time::sleep(backoff) => {}
                        }
                        backoff = next_reconnect_backoff(backoff);
                    }
                }
            }
        }
    }

    Ok(())
}

fn build_subscribe_filters(
    topics: &[&str],
    qos: MqttQos,
) -> Result<Vec<SubscribeFilter>, MqttError> {
    if topics.is_empty() {
        return Err(MqttError::Config(
            "at least one topic is required to subscribe".to_owned(),
        ));
    }
    if topics.iter().any(|topic| topic.trim().is_empty()) {
        return Err(MqttError::Config(
            "topic filters must not be empty".to_owned(),
        ));
    }

    Ok(topics
        .iter()
        .map(|topic| SubscribeFilter::new((*topic).to_owned(), qos.to_rumqttc()))
        .collect())
}
