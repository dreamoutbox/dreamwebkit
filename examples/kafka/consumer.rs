use std::env;

use anyhow::Result;
use dreamwebkit::kafka::{
    KafkaAdmin, KafkaConfig, KafkaConsumer, KafkaError, KafkaSecurity, SaslMechanism,
};
use tokio::signal;
use tracing_subscriber::EnvFilter;

fn load_kafka_config() -> KafkaConfig {
    let mode = env::var("KAFKA_SECURITY").unwrap_or_else(|_| "plaintext".to_owned());
    if mode.eq_ignore_ascii_case("sasl_ssl") {
        let brokers =
            env::var("KAFKA_SECURE_BROKERS").unwrap_or_else(|_| "localhost:9093".to_owned());
        let username = env::var("KAFKA_USERNAME").unwrap_or_else(|_| "dream_kafka".to_owned());
        let password = env::var("KAFKA_PASSWORD").unwrap_or_else(|_| "dream_kafka_pass".to_owned());
        let ca_cert =
            env::var("KAFKA_CA_CERT").unwrap_or_else(|_| ".certs/kafka/ca/ca.crt".to_owned());

        return KafkaConfig::new(brokers)
            .with_client_id("dreamwebkit-kafka-consumer")
            .with_security(KafkaSecurity::sasl_ssl(
                SaslMechanism::ScramSha512,
                username,
                password,
                ca_cert,
            ));
    }

    let brokers = env::var("KAFKA_BROKERS").unwrap_or_else(|_| "localhost:9092".to_owned());
    KafkaConfig::new(brokers).with_client_id("dreamwebkit-kafka-consumer")
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let topic = env::var("KAFKA_TOPIC").unwrap_or_else(|_| "demo-events".to_owned());
    let group_id =
        env::var("KAFKA_GROUP_ID").unwrap_or_else(|_| "dreamwebkit-example-group".to_owned());

    let config = load_kafka_config();
    let admin = KafkaAdmin::new(&config)?;
    admin.create_topic(&topic, 1, 1).await?;

    let consumer = KafkaConsumer::new(&config, &group_id)?;
    consumer.subscribe(&[&topic])?;

    tracing::info!(
        topic,
        group_id,
        brokers = config.brokers(),
        "listening for Kafka messages (Ctrl-C to stop)"
    );

    consumer
        .run(
            async {
                let _ = signal::ctrl_c().await;
            },
            |message| async move {
                let key = message
                    .key
                    .as_deref()
                    .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
                let payload = String::from_utf8_lossy(&message.payload).into_owned();
                tracing::info!(
                    topic = message.topic,
                    partition = message.partition,
                    offset = message.offset,
                    ?key,
                    payload,
                    "received Kafka message"
                );
                Ok::<(), KafkaError>(())
            },
        )
        .await?;

    Ok(())
}
