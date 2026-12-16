#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dreamwebkit_kafka::{
    KafkaAdmin, KafkaConfig, KafkaConsumer, KafkaError, KafkaProducer, KafkaSecurity, SaslMechanism,
};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, oneshot};
use tokio::time::timeout;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SecureAuditEvent {
    actor: String,
    action: String,
}

fn resolve_ca_path() -> PathBuf {
    if let Ok(path) = env::var("KAFKA_CA_CERT") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return candidate;
        }
    }

    let direct = PathBuf::from(".certs/kafka/ca/ca.crt");
    if direct.is_file() {
        return direct;
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.certs/kafka/ca/ca.crt")
}

fn secure_config(username: &str, password: &str) -> KafkaConfig {
    let brokers = env::var("KAFKA_SECURE_BROKERS").unwrap_or_else(|_| "localhost:9093".to_owned());
    KafkaConfig::new(brokers)
        .with_client_id("dreamwebkit-secure-test")
        .with_security(KafkaSecurity::sasl_ssl(
            SaslMechanism::ScramSha512,
            username,
            password,
            resolve_ca_path(),
        ))
}

fn valid_secure_config() -> KafkaConfig {
    let username = env::var("KAFKA_USERNAME").unwrap_or_else(|_| "dream_kafka".to_owned());
    let password = env::var("KAFKA_PASSWORD").unwrap_or_else(|_| "dream_kafka_pass".to_owned());
    secure_config(&username, &password)
}

#[tokio::test]
async fn secure_scram_sha512_produce_and_consume() {
    let config = valid_secure_config();
    let admin = KafkaAdmin::new(&config).expect("secure admin constructs");

    let topic = format!("dreamwebkit-secure-{}", Uuid::new_v4().simple());
    admin
        .create_topic(&topic, 1, 1)
        .await
        .expect("secure create_topic succeeds");

    let producer = KafkaProducer::new(&config).expect("secure producer constructs");
    let event = SecureAuditEvent {
        actor: "alice".to_owned(),
        action: "token.issued".to_owned(),
    };
    let (partition, offset) = producer
        .send_json(&topic, Some("audit-1"), &event)
        .await
        .expect("secure send_json succeeds");
    assert_eq!(partition, 0);
    assert_eq!(offset, 0);

    let group_id = format!("group-secure-{}", Uuid::new_v4().simple());
    let consumer = KafkaConsumer::new(&config, &group_id).expect("secure consumer constructs");
    consumer
        .subscribe(&[&topic])
        .expect("secure subscribe succeeds");

    let received = Arc::new(Mutex::new(Vec::new()));
    let received_ref = Arc::clone(&received);
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    let shutdown_tx = Arc::new(Mutex::new(Some(shutdown_tx)));

    let run_result = timeout(
        Duration::from_secs(20),
        consumer.run(
            async move {
                let _ = shutdown_rx.await;
            },
            move |msg| {
                let received = Arc::clone(&received_ref);
                let shutdown_tx = Arc::clone(&shutdown_tx);
                async move {
                    let mut guard = received.lock().await;
                    guard.push(msg);
                    if let Some(tx) = shutdown_tx.lock().await.take() {
                        let _ = tx.send(());
                    }
                    Ok::<(), KafkaError>(())
                }
            },
        ),
    )
    .await
    .expect("secure consumer completes within timeout");
    run_result.expect("secure consumer run succeeds");

    let messages = received.lock().await;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].key.as_deref(), Some(b"audit-1".as_slice()));
    assert_eq!(
        messages[0]
            .json::<SecureAuditEvent>()
            .expect("valid JSON event"),
        event
    );
}

#[tokio::test]
async fn secure_invalid_credentials_fail() {
    let bad_config = secure_config("dream_kafka", "wrong_password");
    let admin = KafkaAdmin::new(&bad_config).expect("admin client constructs");

    let result = admin.create_topic("dreamwebkit-auth-failure", 1, 1).await;
    assert!(
        matches!(result, Err(KafkaError::Admin(_))),
        "expected KafkaError::Admin on invalid SCRAM credentials, got {result:?}"
    );
}
