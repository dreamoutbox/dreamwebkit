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
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let shutdown_tx = Arc::new(Mutex::new(Some(shutdown_tx)));
    let received: Arc<Mutex<Vec<MqttMessage>>> = Arc::new(Mutex::new(Vec::new()));

    let received_ref = Arc::clone(&received);
    let shutdown_ref = Arc::clone(&shutdown_tx);
    let sub_topic = topic.clone();

    let sub_handle = tokio::spawn(async move {
        subscriber
            .run_with_ready(
                &[sub_topic.as_str()],
                MqttQos::AtLeastOnce,
                ready_tx,
                async move {
                    let _ = shutdown_rx.await;
                },
                move |msg| {
                    let received = Arc::clone(&received_ref);
                    let shutdown_tx = Arc::clone(&shutdown_ref);
                    async move {
                        let mut guard = received.lock().await;
                        guard.push(msg);
                        if let Some(tx) = shutdown_tx.lock().await.take() {
                            let _ = tx.send(());
                        }
                        Ok::<(), MqttError>(())
                    }
                },
            )
            .await
    });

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

    let sub_result = timeout(Duration::from_secs(10), sub_handle)
        .await
        .expect("secure subscriber completes within timeout")
        .expect("secure subscriber task joins cleanly");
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
    let sub_result = timeout(
        Duration::from_secs(10),
        subscriber.run(
            &["dreamwebkit/auth-failure"],
            MqttQos::AtLeastOnce,
            std::future::pending::<()>(),
            |_msg| async { Ok::<(), MqttError>(()) },
        ),
    )
    .await
    .expect("wrong password rejection completes promptly");

    assert!(
        matches!(sub_result, Err(MqttError::Connection(_))),
        "expected MqttError::Connection on wrong password for subscriber, got {sub_result:?}"
    );
}
