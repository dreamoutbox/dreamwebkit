# Kafka Examples

Three runnable examples demonstrating `dreamwebkit::kafka`:

- `kafka_server`: Axum HTTP server exposing `POST /messages` (`{"key": ..., "payload": ...}`) that publishes JSON records to Kafka.
- `kafka_producer`: standalone CLI producer sending a message from arguments or defaults.
- `kafka_consumer`: standalone consumer subscribing to a topic, printing incoming records, and committing offsets manually after processing with `Ctrl-C` shutdown.

## Environment Variables

Shared options:

- `KAFKA_SECURITY`: `plaintext` (default) or `sasl_ssl`.
- `KAFKA_TOPIC`: Kafka topic name (default: `demo-events`).

Dev (`PLAINTEXT`) mode:

- `KAFKA_BROKERS`: bootstrap servers (default: `localhost:9092`).

Secure (`SASL_SSL` + `SCRAM-SHA-512`) mode:

- `KAFKA_SECURE_BROKERS`: bootstrap servers (default: `localhost:9093`).
- `KAFKA_USERNAME`: SCRAM username (default: `dream_kafka`).
- `KAFKA_PASSWORD`: SCRAM password (default: `dream_kafka_pass`).
- `KAFKA_CA_CERT`: path to CA certificate PEM (default: `.certs/kafka/ca/ca.crt`).

Example-specific options:

- `BIND_ADDR` (`kafka_server`): HTTP listen address (default: `127.0.0.1:3000`).
- `KAFKA_GROUP_ID` (`kafka_consumer`): consumer group ID (default: `dreamwebkit-example-group`).

## Start Brokers

```bash
./scripts/compose-up.sh
```

## Run in Dev Mode (`PLAINTEXT`)

Terminal 1 (consumer):

```bash
cargo run --example kafka_consumer --features kafka
```

Terminal 2 (HTTP producer server):

```bash
cargo run --example kafka_server --features "kafka,axum"
```

Terminal 3 (send via HTTP or CLI producer):

```bash
curl -s -X POST http://127.0.0.1:3000/messages \
  -H "content-type: application/json" \
  -d '{"key":"order-1","payload":{"event":"created","amount":2500}}'

cargo run --example kafka_producer --features kafka -- order-2 "hello dev kafka"
```

## Run in Secure Mode (`SASL_SSL` + `SCRAM-SHA-512`)

Terminal 1 (consumer):

```bash
KAFKA_SECURITY=sasl_ssl \
KAFKA_SECURE_BROKERS=localhost:9093 \
KAFKA_USERNAME=dream_kafka \
KAFKA_PASSWORD=dream_kafka_pass \
KAFKA_CA_CERT=.certs/kafka/ca/ca.crt \
cargo run --example kafka_consumer --features kafka
```

Terminal 2 (HTTP producer server):

```bash
KAFKA_SECURITY=sasl_ssl \
KAFKA_SECURE_BROKERS=localhost:9093 \
KAFKA_USERNAME=dream_kafka \
KAFKA_PASSWORD=dream_kafka_pass \
KAFKA_CA_CERT=.certs/kafka/ca/ca.crt \
cargo run --example kafka_server --features "kafka,axum"
```

Terminal 3 (send via HTTP or CLI producer):

```bash
curl -s -X POST http://127.0.0.1:3000/messages \
  -H "content-type: application/json" \
  -d '{"key":"secure-1","payload":{"event":"verified"}}'

KAFKA_SECURITY=sasl_ssl \
KAFKA_SECURE_BROKERS=localhost:9093 \
KAFKA_USERNAME=dream_kafka \
KAFKA_PASSWORD=dream_kafka_pass \
KAFKA_CA_CERT=.certs/kafka/ca/ca.crt \
cargo run --example kafka_producer --features kafka -- secure-2 "hello secure kafka"
```
