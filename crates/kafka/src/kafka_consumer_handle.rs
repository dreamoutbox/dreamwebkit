use std::future;

use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::error::KafkaError;

/// Handle for a running [`crate::KafkaConsumer`] background task.
///
/// Dropping this handle detaches the background task without stopping it.
/// Call [`KafkaConsumerHandle::shutdown`] to request a graceful stop after any
/// in-flight message handler and offset commit complete.
#[derive(Debug)]
pub struct KafkaConsumerHandle {
    shutdown_tx: Option<oneshot::Sender<()>>,
    task: JoinHandle<Result<(), KafkaError>>,
}

impl KafkaConsumerHandle {
    pub(crate) fn new(
        shutdown_tx: oneshot::Sender<()>,
        task: JoinHandle<Result<(), KafkaError>>,
    ) -> Self {
        Self {
            shutdown_tx: Some(shutdown_tx),
            task,
        }
    }

    /// Requests graceful shutdown and awaits completion of the consumer task,
    /// returning any consumer or handler error.
    pub async fn shutdown(mut self) -> Result<(), KafkaError> {
        if let Some(tx) = self.shutdown_tx.take() {
            // Ignore send error if the consumer task has already exited.
            let _ = tx.send(());
        }
        await_task(self.task).await
    }

    /// Awaits completion of the consumer task without requesting shutdown.
    pub async fn wait(self) -> Result<(), KafkaError> {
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

async fn await_task(task: JoinHandle<Result<(), KafkaError>>) -> Result<(), KafkaError> {
    match task.await {
        Ok(result) => result,
        Err(err) => Err(KafkaError::Consumer(format!("consumer task failed: {err}"))),
    }
}
