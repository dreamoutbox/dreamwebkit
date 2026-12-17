#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::sync::Arc;
use std::time::Duration;

use dreamwebkit_mqtt::{
    MqttConfig, MqttCredentials, MqttError, MqttMessage, MqttPublisher, MqttQos, MqttSecurity,
    MqttSubscriber,
};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, oneshot};
use tokio::time::timeout;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SensorReading {
    sensor_id: String,
    celsius: i32,
}

fn dev_host() -> String {
    env::var("MQTT_HOST").unwrap_or_else(|_| "localhost".to_owned())
}

fn dev_port() -> u16 {
    env::var("MQTT_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1883)
}

fn unique_id(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::new_v4().simple())
}

#[tokio::test]
async fn dev_publish_and_subscribe_raw_and_json() {
    let topic = unique_id("dreamwebkit/dev");
    let sub_config = MqttConfig::new(dev_host(), dev_port(), unique_id("sub-dev"));
    let pub_config = MqttConfig::new(dev_host(), dev_port(), unique_id("pub-dev"));

    let subscriber = MqttSubscriber::new(&sub_config).expect("subscriber constructs");
    let (ready_tx, ready_rx) = oneshot::channel();
    let (done_tx, done_rx) = oneshot::channel::<()>();
    let done_tx = Arc::new(Mutex::new(Some(done_tx)));
    let received: Arc<Mutex<Vec<MqttMessage>>> = Arc::new(Mutex::new(Vec::new()));

    let received_ref = Arc::clone(&received);
    let done_ref = Arc::clone(&done_tx);

    let sub_handle = subscriber
        .run_with_ready(
            &[topic.as_str()],
            MqttQos::AtLeastOnce,
            ready_tx,
            move |msg| {
                let received = Arc::clone(&received_ref);
                let done_tx = Arc::clone(&done_ref);
                async move {
                    let mut guard = received.lock().await;
                    guard.push(msg);
                    if guard.len() >= 2
                        && let Some(tx) = done_tx.lock().await.take()
                    {
                        let _ = tx.send(());
                    }
                    Ok::<(), MqttError>(())
                }
            },
        )
        .expect("subscriber starts");

    timeout(Duration::from_secs(10), ready_rx)
        .await
        .expect("subscriber becomes ready within timeout")
        .expect("ready channel completes");

    let publisher = MqttPublisher::connect(&pub_config)
        .await
        .expect("publisher connects to dev broker");

    publisher
        .publish(&topic, MqttQos::AtLeastOnce, false, b"hello raw mqtt")
        .await
        .expect("raw publish succeeds");

    let reading = SensorReading {
        sensor_id: "zone-a".to_owned(),
        celsius: 23,
    };
    publisher
        .publish_json(&topic, MqttQos::AtLeastOnce, false, &reading)
        .await
        .expect("json publish succeeds");

    timeout(Duration::from_secs(10), done_rx)
        .await
        .expect("subscriber receives 2 messages within timeout")
        .expect("done signal completes");

    let sub_result = timeout(Duration::from_secs(10), sub_handle.shutdown())
        .await
        .expect("subscriber shuts down within timeout");
    sub_result.expect("subscriber run succeeds");

    publisher.disconnect().await.expect("disconnect succeeds");

    let messages = received.lock().await;
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].topic, topic);
    assert_eq!(
        messages[0].payload_str().expect("valid UTF-8"),
        "hello raw mqtt"
    );
    assert_eq!(messages[0].qos, MqttQos::AtLeastOnce);
    assert!(!messages[0].retain);

    assert_eq!(messages[1].topic, topic);
    assert_eq!(
        messages[1].json::<SensorReading>().expect("valid JSON"),
        reading
    );
}

#[test]
fn config_validation_and_credentials_debug_redaction() {
    let creds = MqttCredentials::new("dream", "super-secret-mqtt-pass");
    let creds_debug = format!("{creds:?}");
    assert!(!creds_debug.contains("super-secret-mqtt-pass"));
    assert!(creds_debug.contains("[REDACTED]"));
    assert!(creds_debug.contains("dream"));

    let empty_host = MqttConfig::new("   ", 1883, "client-1");
    assert!(matches!(
        MqttSubscriber::new(&empty_host),
        Err(MqttError::Config(_))
    ));

    let zero_port = MqttConfig::new("localhost", 0, "client-1");
    assert!(matches!(
        MqttSubscriber::new(&zero_port),
        Err(MqttError::Config(_))
    ));

    let missing_ca = MqttConfig::new("localhost", 8883, "client-1")
        .with_security(MqttSecurity::tls("does-not-exist/ca.crt"))
        .with_credentials(creds);
    let config_debug = format!("{missing_ca:?}");
    assert!(!config_debug.contains("super-secret-mqtt-pass"));
    assert!(config_debug.contains("[REDACTED]"));

    assert!(matches!(
        MqttSubscriber::new(&missing_ca),
        Err(MqttError::Config(_))
    ));
}
