#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::path::PathBuf;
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
struct SecureTelemetry {
    device: String,
    status: String,
}

fn resolve_ca_path() -> PathBuf {
    if let Ok(path) = env::var("MQTT_CA_CERT") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return candidate;
        }
    }

    let direct = PathBuf::from(".certs/mqtt/ca/ca.crt");
    if direct.is_file() {
        return direct;
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.certs/mqtt/ca/ca.crt")
}

fn secure_host() -> String {
    env::var("MQTT_HOST").unwrap_or_else(|_| "localhost".to_owned())
}

fn secure_port() -> u16 {
    env::var("MQTT_SECURE_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8883)
}

fn unique_id(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::new_v4().simple())
}

fn secure_config(client_id: &str, username: &str, password: &str) -> MqttConfig {
    MqttConfig::new(secure_host(), secure_port(), client_id)
        .with_security(MqttSecurity::tls(resolve_ca_path()))
        .with_credentials(MqttCredentials::new(username, password))
}

fn valid_secure_config(client_id: &str) -> MqttConfig {
    let username = env::var("MQTT_USERNAME").unwrap_or_else(|_| "dream".to_owned());
    let password = env::var("MQTT_PASSWORD").unwrap_or_else(|_| "dream_mqtt_pass".to_owned());
    secure_config(client_id, &username, &password)
}

#[tokio::test]
async fn secure_tls_publish_and_subscribe() {
    let topic = unique_id("dreamwebkit/secure");
    let sub_config = valid_secure_config(&unique_id("sub-secure"));
    let pub_config = valid_secure_config(&unique_id("pub-secure"));

    let subscriber = MqttSubscriber::new(&sub_config).expect("secure subscriber constructs");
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
                    if let Some(tx) = done_tx.lock().await.take() {
                        let _ = tx.send(());
                    }
                    Ok::<(), MqttError>(())
                }
            },
        )
        .expect("secure subscriber starts");

    timeout(Duration::from_secs(10), ready_rx)
        .await
        .expect("secure subscriber becomes ready within timeout")
        .expect("ready channel completes");

    let publisher = MqttPublisher::connect(&pub_config)
        .await
        .expect("publisher connects to secure TLS broker");

    let telemetry = SecureTelemetry {
        device: "gateway-1".to_owned(),
        status: "online".to_owned(),
    };
    publisher
        .publish_json(&topic, MqttQos::AtLeastOnce, false, &telemetry)
        .await
        .expect("secure json publish succeeds");

    timeout(Duration::from_secs(10), done_rx)
        .await
        .expect("secure subscriber receives message within timeout")
        .expect("done signal completes");

    let sub_result = timeout(Duration::from_secs(10), sub_handle.shutdown())
        .await
        .expect("secure subscriber shuts down within timeout");
    sub_result.expect("secure subscriber run succeeds");

    publisher
        .disconnect()
        .await
        .expect("secure disconnect succeeds");

    let messages = received.lock().await;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].topic, topic);
    assert_eq!(
        messages[0]
            .json::<SecureTelemetry>()
            .expect("valid JSON telemetry"),
        telemetry
    );
}

#[tokio::test]
async fn secure_wrong_password_is_rejected() {
    let bad_config = secure_config(&unique_id("bad-auth"), "dream", "wrong_password");

    let pub_result = MqttPublisher::connect(&bad_config).await;
    assert!(
        matches!(pub_result, Err(MqttError::Connection(_))),
        "expected MqttError::Connection on wrong password for publisher, got {pub_result:?}"
    );

    let subscriber = MqttSubscriber::new(&bad_config).expect("subscriber constructs");
    let handle = subscriber
        .run(
            &["dreamwebkit/auth-failure"],
            MqttQos::AtLeastOnce,
            |_msg| async { Ok::<(), MqttError>(()) },
        )
        .expect("subscriber starts");
    let sub_result = timeout(Duration::from_secs(10), handle.wait())
        .await
        .expect("wrong password rejection completes promptly");

    assert!(
        matches!(sub_result, Err(MqttError::Connection(_))),
        "expected MqttError::Connection on wrong password for subscriber, got {sub_result:?}"
    );
}
