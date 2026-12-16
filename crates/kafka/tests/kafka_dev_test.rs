#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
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
struct TestEvent {
    id: u64,
    kind: String,
}

fn dev_brokers() -> String {
    env::var("KAFKA_BROKERS").unwrap_or_else(|_| "localhost:9092".to_owned())
}

fn unique_name(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::new_v4().simple())
}

#[tokio::test]
async fn dev_produce_consume_and_manual_commit() {
    let config = KafkaConfig::new(dev_brokers()).with_client_id("dreamwebkit-dev-test");
    let admin = KafkaAdmin::new(&config).expect("admin client constructs");

    let topic = unique_name("dreamwebkit-dev");
    admin
        .create_topic(&topic, 1, 1)
        .await
        .expect("create_topic succeeds");
    admin
        .create_topic(&topic, 1, 1)
        .await
        .expect("create_topic is idempotent");

    let producer = KafkaProducer::new(&config).expect("producer constructs");
    let (p1, o1) = producer
        .send(&topic, Some(b"raw-key"), b"hello raw kafka")
        .await
        .expect("raw send succeeds");
    assert_eq!(p1, 0);
    assert_eq!(o1, 0);

    let event = TestEvent {
        id: 42,
        kind: "order.created".to_owned(),
    };
    let (p2, o2) = producer
        .send_json(&topic, Some("json-key"), &event)
        .await
        .expect("json send succeeds");
    assert_eq!(p2, 0);
    assert_eq!(o2, 1);

    let group_id = unique_name("group-dev");
    let consumer = KafkaConsumer::new(&config, &group_id).expect("consumer constructs");
    consumer.subscribe(&[&topic]).expect("subscribe succeeds");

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
                    if guard.len() >= 2
                        && let Some(tx) = shutdown_tx.lock().await.take()
                    {
                        let _ = tx.send(());
                    }
                    Ok::<(), KafkaError>(())
                }
            },
        ),
    )
    .await
    .expect("first consumer completes within timeout");
    run_result.expect("consumer run succeeds");

    let messages = received.lock().await;
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].key.as_deref(), Some(b"raw-key".as_slice()));
    assert_eq!(
        messages[0].payload_str().expect("valid UTF-8"),
        "hello raw kafka"
    );
    assert_eq!(messages[1].key.as_deref(), Some(b"json-key".as_slice()));
    assert_eq!(messages[1].json::<TestEvent>().expect("valid JSON"), event);
    drop(messages);
    drop(consumer);

    // Produce a third message and verify a new consumer in the same group
    // starts from the committed offset (offset 2) instead of re-reading 0 and 1.
    let (_p3, o3) = producer
        .send(&topic, Some(b"third-key"), b"after-commit")
        .await
        .expect("third send succeeds");
    assert_eq!(o3, 2);

    let consumer_two = KafkaConsumer::new(&config, &group_id).expect("second consumer constructs");
    consumer_two
        .subscribe(&[&topic])
        .expect("second subscribe succeeds");

    let second_batch = Arc::new(Mutex::new(Vec::new()));
    let second_batch_ref = Arc::clone(&second_batch);
    let (shutdown2_tx, shutdown2_rx) = oneshot::channel::<()>();
    let shutdown2_tx = Arc::new(Mutex::new(Some(shutdown2_tx)));

    let run2_result = timeout(
        Duration::from_secs(20),
        consumer_two.run(
            async move {
                let _ = shutdown2_rx.await;
            },
            move |msg| {
                let second_batch = Arc::clone(&second_batch_ref);
                let shutdown2_tx = Arc::clone(&shutdown2_tx);
                async move {
                    let mut guard = second_batch.lock().await;
                    guard.push(msg);
                    if let Some(tx) = shutdown2_tx.lock().await.take() {
                        let _ = tx.send(());
                    }
                    Ok::<(), KafkaError>(())
                }
            },
        ),
    )
    .await
    .expect("second consumer completes within timeout");
    run2_result.expect("second consumer run succeeds");

    let second_messages = second_batch.lock().await;
    assert_eq!(second_messages.len(), 1);
    assert_eq!(second_messages[0].offset, 2);
    assert_eq!(
        second_messages[0].payload_str().expect("valid UTF-8"),
        "after-commit"
    );
}

#[test]
fn config_validation_and_debug_redaction() {
    let empty_brokers = KafkaConfig::new("   ");
    assert!(matches!(
        KafkaProducer::new(&empty_brokers),
        Err(KafkaError::Config(_))
    ));

    let missing_ca = KafkaConfig::new(dev_brokers()).with_security(KafkaSecurity::sasl_ssl(
        SaslMechanism::ScramSha512,
        "dream_kafka",
        "super-secret-password",
        "does-not-exist/ca.crt",
    ));
    let debug_output = format!("{missing_ca:?}");
    assert!(!debug_output.contains("super-secret-password"));
    assert!(debug_output.contains("[REDACTED]"));

    assert!(matches!(
        KafkaAdmin::new(&missing_ca),
        Err(KafkaError::Config(_))
    ));
}
