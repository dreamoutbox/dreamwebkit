use std::env;

use anyhow::Result;
use dreamwebkit::mqtt::{MqttConfig, MqttCredentials, MqttPublisher, MqttQos, MqttSecurity};
use tracing_subscriber::EnvFilter;

fn load_mqtt_config() -> Result<MqttConfig> {
    let host = env::var("MQTT_HOST").unwrap_or_else(|_| "localhost".to_owned());
    let mode = env::var("MQTT_SECURITY").unwrap_or_else(|_| "plaintext".to_owned());

    if mode.eq_ignore_ascii_case("tls") {
        let port: u16 = env::var("MQTT_SECURE_PORT")
            .unwrap_or_else(|_| "8883".to_owned())
            .parse()?;
        let username = env::var("MQTT_USERNAME").unwrap_or_else(|_| "dream".to_owned());
        let password = env::var("MQTT_PASSWORD").unwrap_or_else(|_| "dream_mqtt_pass".to_owned());
        let ca_cert =
            env::var("MQTT_CA_CERT").unwrap_or_else(|_| ".certs/mqtt/ca/ca.crt".to_owned());

        return Ok(MqttConfig::new(host, port, "dreamwebkit-mqtt-producer")
            .with_security(MqttSecurity::tls(ca_cert))
            .with_credentials(MqttCredentials::new(username, password)));
    }

    let port: u16 = env::var("MQTT_PORT")
        .unwrap_or_else(|_| "1883".to_owned())
        .parse()?;
    Ok(MqttConfig::new(host, port, "dreamwebkit-mqtt-producer"))
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let mut args = env::args().skip(1);
    let payload = args
        .next()
        .or_else(|| env::var("MQTT_MESSAGE").ok())
        .unwrap_or_else(|| "hello from dreamwebkit-mqtt producer".to_owned());
    let topic = env::var("MQTT_TOPIC").unwrap_or_else(|_| "dreamwebkit/demo".to_owned());

    let config = load_mqtt_config()?;
    let publisher = MqttPublisher::connect(&config).await?;
    publisher
        .publish(&topic, MqttQos::AtLeastOnce, false, payload.as_bytes())
        .await?;
    publisher.disconnect().await?;

    tracing::info!(topic, payload, "published message to MQTT broker");
    Ok(())
}
