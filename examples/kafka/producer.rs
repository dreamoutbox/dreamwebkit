use std::env;

use anyhow::Result;
use dreamwebkit::kafka::{KafkaAdmin, KafkaConfig, KafkaProducer, KafkaSecurity, SaslMechanism};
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
            .with_client_id("dreamwebkit-kafka-producer")
            .with_security(KafkaSecurity::sasl_ssl(
                SaslMechanism::ScramSha512,
                username,
                password,
                ca_cert,
            ));
    }

    let brokers = env::var("KAFKA_BROKERS").unwrap_or_else(|_| "localhost:9092".to_owned());
    KafkaConfig::new(brokers).with_client_id("dreamwebkit-kafka-producer")
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let mut args = env::args().skip(1);
    let key = args
        .next()
        .or_else(|| env::var("KAFKA_KEY").ok())
        .unwrap_or_else(|| "example-key".to_owned());
    let payload = args
        .next()
        .or_else(|| env::var("KAFKA_MESSAGE").ok())
        .unwrap_or_else(|| "hello from dreamwebkit-kafka producer".to_owned());
    let topic = env::var("KAFKA_TOPIC").unwrap_or_else(|_| "demo-events".to_owned());

    let config = load_kafka_config();
    let admin = KafkaAdmin::new(&config)?;
    admin.create_topic(&topic, 1, 1).await?;

    let producer = KafkaProducer::new(&config)?;
    let (partition, offset) = producer
        .send(&topic, Some(key.as_bytes()), payload.as_bytes())
        .await?;

    tracing::info!(
        topic,
        partition,
        offset,
        key,
        payload,
        "published message to Kafka"
    );
    Ok(())
}
