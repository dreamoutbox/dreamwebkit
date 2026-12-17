#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::{self, timeout};

use crate::error::MqttError;
use crate::mqtt_subscriber_handle::{MqttSubscriberHandle, wait_for_shutdown};

#[tokio::test]
async fn shutdown_stops_background_task_cleanly() {
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let task = tokio::spawn(async move {
        let mut shutdown_rx = Some(shutdown_rx);
        wait_for_shutdown(&mut shutdown_rx).await;
        Ok(())
    });

    let handle = MqttSubscriberHandle::new(shutdown_tx, task);
    let result = timeout(Duration::from_secs(2), handle.shutdown())
        .await
        .expect("shutdown completes promptly");
    assert!(result.is_ok());
}

#[tokio::test]
async fn dropping_handle_detaches_without_triggering_shutdown() {
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let (proceed_tx, proceed_rx) = oneshot::channel::<()>();
    let (completed_tx, completed_rx) = oneshot::channel::<bool>();

    let task = tokio::spawn(async move {
        let mut shutdown_rx = Some(shutdown_rx);
        let saw_shutdown = tokio::select! {
            () = wait_for_shutdown(&mut shutdown_rx) => true,
            _ = proceed_rx => false,
        };
        let _ = completed_tx.send(saw_shutdown);
        Ok(())
    });

    let handle = MqttSubscriberHandle::new(shutdown_tx, task);
    drop(handle);

    // Yield briefly so the spawned task observes the dropped sender before proceed_tx fires.
    time::sleep(Duration::from_millis(20)).await;
    proceed_tx.send(()).expect("task should still be running");

    let saw_shutdown = timeout(Duration::from_secs(2), completed_rx)
        .await
        .expect("detached task completes")
        .expect("completion channel delivers result");
    assert!(
        !saw_shutdown,
        "dropping MqttSubscriberHandle must detach instead of triggering shutdown"
    );
}

#[tokio::test]
async fn wait_propagates_task_error_without_requesting_shutdown() {
    let (shutdown_tx, _shutdown_rx) = oneshot::channel();
    let task = tokio::spawn(async move { Err(MqttError::Handler("boom".to_owned())) });

    let handle = MqttSubscriberHandle::new(shutdown_tx, task);
    let result = timeout(Duration::from_secs(2), handle.wait())
        .await
        .expect("wait completes promptly");
    assert!(matches!(result, Err(MqttError::Handler(msg)) if msg == "boom"));
}
