use std::env;
use std::net::SocketAddr;

use anyhow::Result;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use dreamwebkit::mqtt::{
    MqttConfig, MqttCredentials, MqttError, MqttPublisher, MqttQos, MqttSecurity,
};
use http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::signal;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    publisher: MqttPublisher,
    default_topic: String,
}

#[derive(Deserialize)]
struct PublishRequest {
    topic: Option<String>,
    #[serde(default)]
    retain: bool,
    payload: Value,
}

#[derive(Serialize)]
struct PublishResponse {
    topic: String,
    retained: bool,
}

async fn publish_message(
    State(state): State<AppState>,
    Json(req): Json<PublishRequest>,
) -> impl IntoResponse {
    let topic = req
        .topic
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| state.default_topic.clone());

    match state
        .publisher
        .publish_json(&topic, MqttQos::AtLeastOnce, req.retain, &req.payload)
        .await
    {
        Ok(()) => (
            StatusCode::OK,
            Json(PublishResponse {
                topic,
                retained: req.retain,
            }),
        )
            .into_response(),
        Err(err) => map_mqtt_error(err).into_response(),
    }
}

fn map_mqtt_error(err: MqttError) -> (StatusCode, String) {
    let status = match err {
        MqttError::Config(_) | MqttError::Serialization(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, err.to_string())
}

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

        return Ok(MqttConfig::new(host, port, "dreamwebkit-mqtt-server")
            .with_security(MqttSecurity::tls(ca_cert))
            .with_credentials(MqttCredentials::new(username, password)));
    }

    let port: u16 = env::var("MQTT_PORT")
        .unwrap_or_else(|_| "1883".to_owned())
        .parse()?;
    Ok(MqttConfig::new(host, port, "dreamwebkit-mqtt-server"))
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let bind_addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_owned())
        .parse()?;
    let default_topic = env::var("MQTT_TOPIC").unwrap_or_else(|_| "dreamwebkit/demo".to_owned());

    let config = load_mqtt_config()?;
    let publisher = MqttPublisher::connect(&config).await?;
    let state = AppState {
        publisher: publisher.clone(),
        default_topic,
    };

    let app = Router::new()
        .route("/messages", post(publish_message))
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(
        %bind_addr,
        host = config.host(),
        port = config.port(),
        "mqtt_server example listening"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = signal::ctrl_c().await;
            tracing::info!("shutting down mqtt_server");
        })
        .await?;

    publisher.disconnect().await?;
    Ok(())
}
