# MQTT Examples

Three runnable examples demonstrating `dreamwebkit::mqtt`:

- `mqtt_server`: Axum HTTP server exposing `POST /messages` (`{"topic": ..., "retain": ..., "payload": ...}`) that publishes JSON messages to MQTT.
- `mqtt_producer`: standalone CLI producer sending a message from arguments or defaults.
- `mqtt_consumer`: standalone subscriber listening on a topic and printing incoming messages until `Ctrl-C`.

## Environment Variables

Shared options:

- `MQTT_SECURITY`: `plaintext` (default) or `tls`.
- `MQTT_HOST`: broker hostname (default: `localhost`).
- `MQTT_TOPIC`: MQTT topic name/filter (default: `dreamwebkit/demo`).

Dev (`plaintext`) mode:

- `MQTT_PORT`: plaintext broker port (default: `1883`).

Secure (`tls` + username/password) mode:

- `MQTT_SECURE_PORT`: TLS broker port (default: `8883`).
- `MQTT_USERNAME`: MQTT username (default: `dream`).
- `MQTT_PASSWORD`: MQTT password (default: `dream_mqtt_pass`).
- `MQTT_CA_CERT`: path to CA certificate PEM (default: `.certs/mqtt/ca/ca.crt`).

Example-specific options:

- `BIND_ADDR` (`mqtt_server`): HTTP listen address (default: `127.0.0.1:3000`).
- `MQTT_MESSAGE` (`mqtt_producer`): payload string if no CLI argument is given.

## Start Brokers

```bash
./scripts/compose-up.sh
```

## Run in Dev Mode (`plaintext`)

Terminal 1 (subscriber):

```bash
cargo run --example mqtt_consumer --features mqtt
```

Terminal 2 (HTTP publisher server):

```bash
cargo run --example mqtt_server --features "mqtt,axum"
```

Terminal 3 (publish via HTTP or CLI producer):

```bash
curl -s -X POST http://127.0.0.1:3000/messages \
  -H "content-type: application/json" \
  -d '{"payload":{"sensor":"zone-a","celsius":22.5}}'

cargo run --example mqtt_producer --features mqtt -- "hello dev mqtt"
```

## Run in Secure Mode (`tls` + username/password)

Terminal 1 (subscriber):

```bash
MQTT_SECURITY=tls \
MQTT_HOST=localhost \
MQTT_SECURE_PORT=8883 \
MQTT_USERNAME=dream \
MQTT_PASSWORD=dream_mqtt_pass \
MQTT_CA_CERT=.certs/mqtt/ca/ca.crt \
cargo run --example mqtt_consumer --features mqtt
```

Terminal 2 (HTTP publisher server):

```bash
MQTT_SECURITY=tls \
MQTT_HOST=localhost \
MQTT_SECURE_PORT=8883 \
MQTT_USERNAME=dream \
MQTT_PASSWORD=dream_mqtt_pass \
MQTT_CA_CERT=.certs/mqtt/ca/ca.crt \
cargo run --example mqtt_server --features "mqtt,axum"
```

Terminal 3 (publish via HTTP or CLI producer):

```bash
curl -s -X POST http://127.0.0.1:3000/messages \
  -H "content-type: application/json" \
  -d '{"payload":{"sensor":"secure-gateway","status":"ok"}}'

MQTT_SECURITY=tls \
MQTT_HOST=localhost \
MQTT_SECURE_PORT=8883 \
MQTT_USERNAME=dream \
MQTT_PASSWORD=dream_mqtt_pass \
MQTT_CA_CERT=.certs/mqtt/ca/ca.crt \
cargo run --example mqtt_producer --features mqtt -- "hello secure mqtt"
```
