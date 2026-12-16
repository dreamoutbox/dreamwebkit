use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rumqttc::{AsyncClient, ConnectionError, Event, EventLoop, Outgoing, Packet};
use serde::Serialize;
use tokio::sync::watch;
use tokio::time;

use crate::error::MqttError;
use crate::mqtt_config::{INITIAL_RECONNECT_BACKOFF, MqttConfig, next_reconnect_backoff};
use crate::mqtt_qos::MqttQos;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const DISCONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const EVENTLOOP_CAPACITY: usize = 100;

/// Asynchronous MQTT publisher backed by `rumqttc::AsyncClient` and a background event loop.
#[derive(Clone, Debug)]
pub struct MqttPublisher {
    client: AsyncClient,
    disconnecting: Arc<AtomicBool>,
    closed_rx: watch::Receiver<bool>,
}

impl MqttPublisher {
    /// Connects to the configured MQTT broker, awaits the initial `ConnAck`, and spawns
    /// a background task to drive the event loop with bounded reconnect backoff.
    pub async fn connect(config: &MqttConfig) -> Result<Self, MqttError> {
        let options = config.to_mqtt_options()?;
        let (client, mut eventloop) = AsyncClient::new(options, EVENTLOOP_CAPACITY);

        await_initial_connack(&mut eventloop).await?;

        let disconnecting = Arc::new(AtomicBool::new(false));
        let (closed_tx, closed_rx) = watch::channel(false);
        tokio::spawn(drive_eventloop(
            eventloop,
            Arc::clone(&disconnecting),
            closed_tx,
        ));

        Ok(Self {
            client,
            disconnecting,
            closed_rx,
        })
    }

    /// Publishes raw `payload` bytes to `topic` with the specified `qos` and `retain` flag.
    pub async fn publish(
        &self,
        topic: &str,
        qos: MqttQos,
        retain: bool,
        payload: impl Into<Vec<u8>>,
    ) -> Result<(), MqttError> {
        if topic.trim().is_empty() {
            return Err(MqttError::Config("topic must not be empty".to_owned()));
        }

        self.client
            .publish(topic, qos.to_rumqttc(), retain, payload)
            .await
            .map_err(|err| MqttError::Publish(err.to_string()))
    }

    /// Serializes `value` as JSON and publishes it to `topic`.
    pub async fn publish_json<T: Serialize>(
        &self,
        topic: &str,
        qos: MqttQos,
        retain: bool,
        value: &T,
    ) -> Result<(), MqttError> {
        let payload = serde_json::to_vec(value).map_err(|err| {
            MqttError::Serialization(format!("failed to encode JSON payload: {err}"))
        })?;
        self.publish(topic, qos, retain, payload).await
    }

    /// Gracefully disconnects from the MQTT broker and waits for the background event loop to flush.
    pub async fn disconnect(&self) -> Result<(), MqttError> {
        self.disconnecting.store(true, Ordering::SeqCst);
        self.client
            .disconnect()
            .await
            .map_err(|err| MqttError::Connection(err.to_string()))?;

        let mut closed_rx = self.closed_rx.clone();
        // Best-effort wait for the background loop to flush DISCONNECT and exit.
        let _ = time::timeout(DISCONNECT_TIMEOUT, closed_rx.wait_for(|&closed| closed)).await;
        Ok(())
    }
}

async fn await_initial_connack(eventloop: &mut EventLoop) -> Result<(), MqttError> {
    match time::timeout(CONNECT_TIMEOUT, eventloop.poll()).await {
        Ok(Ok(Event::Incoming(Packet::ConnAck(_)))) => Ok(()),
        Ok(Ok(other)) => Err(MqttError::Connection(format!(
            "expected ConnAck during initial connect, got {other:?}"
        ))),
        Ok(Err(ConnectionError::ConnectionRefused(code))) => Err(MqttError::Connection(format!(
            "broker refused connection: {code:?}"
        ))),
        Ok(Err(err)) => Err(MqttError::Connection(err.to_string())),
        Err(_) => Err(MqttError::Connection(
            "timed out connecting to MQTT broker".to_owned(),
        )),
    }
}

async fn drive_eventloop(
    mut eventloop: EventLoop,
    disconnecting: Arc<AtomicBool>,
    closed_tx: watch::Sender<bool>,
) {
    let mut backoff = INITIAL_RECONNECT_BACKOFF;

    loop {
        match eventloop.poll().await {
            Ok(Event::Outgoing(Outgoing::Disconnect)) if disconnecting.load(Ordering::SeqCst) => {
                tracing::debug!("MQTT publisher disconnected cleanly");
                break;
            }
            Ok(_) => {
                backoff = INITIAL_RECONNECT_BACKOFF;
            }
            Err(ConnectionError::RequestsDone) => {
                tracing::debug!("MQTT publisher request channel closed");
                break;
            }
            Err(ConnectionError::ConnectionRefused(code)) => {
                tracing::error!(?code, "MQTT publisher connection refused by broker");
                break;
            }
            Err(err) => {
                if disconnecting.load(Ordering::SeqCst) {
                    tracing::debug!(error = %err, "MQTT publisher stopped during disconnect");
                    break;
                }
                tracing::warn!(
                    error = %err,
                    delay_ms = backoff.as_millis(),
                    "MQTT publisher eventloop error; reconnecting"
                );
                time::sleep(backoff).await;
                backoff = next_reconnect_backoff(backoff);
            }
        }
    }

    // Ignore error when all MqttPublisher clones have already been dropped.
    let _ = closed_tx.send(true);
}
