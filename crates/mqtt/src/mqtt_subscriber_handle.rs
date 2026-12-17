use std::future;

use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::error::MqttError;

/// Handle for a running [`crate::MqttSubscriber`] background task.
///
/// Dropping this handle detaches the background task without stopping it.
/// Call [`MqttSubscriberHandle::shutdown`] to request a graceful disconnect and
/// await completion of any in-flight message handler.
#[derive(Debug)]
pub struct MqttSubscriberHandle {
    shutdown_tx: Option<oneshot::Sender<()>>,
    task: JoinHandle<Result<(), MqttError>>,
}

impl MqttSubscriberHandle {
    pub(crate) fn new(
        shutdown_tx: oneshot::Sender<()>,
        task: JoinHandle<Result<(), MqttError>>,
    ) -> Self {
        Self {
            shutdown_tx: Some(shutdown_tx),
            task,
        }
    }

    /// Requests graceful shutdown and awaits completion of the subscriber task,
    /// returning any connection, subscription, or handler error.
    pub async fn shutdown(mut self) -> Result<(), MqttError> {
        if let Some(tx) = self.shutdown_tx.take() {
            // Ignore send error if the subscriber task has already exited.
            let _ = tx.send(());
        }
        await_task(self.task).await
    }

    /// Awaits completion of the subscriber task without requesting shutdown.
    pub async fn wait(self) -> Result<(), MqttError> {
        let Self {
            shutdown_tx: _shutdown_tx,
            task,
        } = self;
        await_task(task).await
    }
}

pub(crate) async fn wait_for_shutdown(rx: &mut Option<oneshot::Receiver<()>>) {
    if let Some(receiver) = rx {
        let received = receiver.await.is_ok();
        *rx = None;
        if received {
            return;
        }
    }
    future::pending::<()>().await;
}

async fn await_task(task: JoinHandle<Result<(), MqttError>>) -> Result<(), MqttError> {
    match task.await {
        Ok(result) => result,
        Err(err) => Err(MqttError::Subscribe(format!(
            "subscriber task failed: {err}"
        ))),
    }
}
