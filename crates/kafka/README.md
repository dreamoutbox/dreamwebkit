# dreamwebkit-kafka

Reusable Kafka producer, consumer, and topic administration client built on `rdkafka`.

## Features

- `KafkaConfig`, `KafkaSecurity`, `SaslMechanism`: supports unauthenticated `PLAINTEXT` brokers and `SASL_SSL` (`SCRAM-SHA-512`) brokers with custom CA verification (`Password` redacted in `Debug`).
- `KafkaAdmin`: idempotent `create_topic` (ignores `TopicAlreadyExists`).
- `KafkaProducer`: async `send` for raw payloads and `send_json` for `serde::Serialize` payloads.
- `KafkaConsumer` / `KafkaConsumerHandle`: background consumption with manual offset commits (`CommitMode::Sync`) executed only after the message handler returns `Ok(())`, and graceful shutdown via `handle.shutdown().await`.
- `KafkaMessage`: owned record (`topic`, `partition`, `offset`, `key`, `payload`, `timestamp_ms`) with `payload_str()` and `json::<T>()` helpers.

## Quick Example

```rust,no_run
use dreamwebkit_kafka::{KafkaAdmin, KafkaConfig, KafkaProducer};

# async fn run() -> Result<(), dreamwebkit_kafka::KafkaError> {
let config = KafkaConfig::new("localhost:9092").with_client_id("my-app");
let admin = KafkaAdmin::new(&config)?;
admin.create_topic("events", 1, 1).await?;

let producer = KafkaProducer::new(&config)?;
let (partition, offset) = producer.send("events", Some(b"k1"), b"hello kafka").await?;
println!("published to partition={partition} offset={offset}");
# Ok(())
# }
```
