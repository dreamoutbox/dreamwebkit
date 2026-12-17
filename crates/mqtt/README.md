# dreamwebkit-mqtt

Reusable MQTT publisher and subscriber client built on `rumqttc`, supporting both unencrypted development brokers and TLS + username/password authenticated brokers.

## Features

- `MqttConfig`, `MqttSecurity`, `MqttCredentials`, `MqttQos`: shared broker configuration supporting `Plaintext` and `Tls` (PEM CA verification via `rustls`) with passwords redacted in `Debug` output.
- `MqttPublisher`: connects with initial `ConnAck` verification, drives the event loop in the background with bounded reconnect backoff, and provides `publish`, `publish_json`, and `disconnect`.
- `MqttSubscriber` / `MqttSubscriberHandle`: spawns a background task that subscribes (and automatically resubscribes on reconnect) upon every `ConnAck`, invokes an async handler with owned [`MqttMessage`] values, and stops cleanly via `handle.shutdown().await` (`run_with_ready` signals once `SubAck` is confirmed).
- `MqttMessage`: owned payload (`topic`, `payload`, `qos`, `retain`) with `payload_str()` and `json::<T>()` helpers.

## Quick Example

```rust,no_run
use dreamwebkit_mqtt::{MqttConfig, MqttPublisher, MqttQos};

# async fn run() -> Result<(), dreamwebkit_mqtt::MqttError> {
let config = MqttConfig::new("localhost", 1883, "my-publisher");
let publisher = MqttPublisher::connect(&config).await?;
publisher
    .publish("sensors/temp", MqttQos::AtLeastOnce, false, b"22.5".to_vec())
    .await?;
publisher.disconnect().await?;
# Ok(())
# }
```
