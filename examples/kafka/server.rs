use std::env;
use std::net::SocketAddr;

use anyhow::Result;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use dreamwebkit::kafka::{
    KafkaAdmin, KafkaConfig, KafkaError, KafkaProducer, KafkaSecurity, SaslMechanism,
};
use http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::signal;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    producer: KafkaProducer,
    default_topic: String,
}

#[derive(Deserialize)]
struct PublishRequest {
    topic: Option<String>,
    key: Option<String>,
    payload: Value,
}

#[derive(Serialize)]
struct PublishResponse {
    topic: String,
    partition: i32,
    offset: i64,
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
        .producer
        .send_json(&topic, req.key.as_deref(), &req.payload)
        .await
    {
        Ok((partition, offset)) => (
            StatusCode::OK,
            Json(PublishResponse {
                topic,
                partition,
                offset,
            }),
        )
            .into_response(),
        Err(err) => map_kafka_error(err).into_response(),
    }
}

fn map_kafka_error(err: KafkaError) -> (StatusCode, String) {
    let status = match err {
        KafkaError::Config(_) | KafkaError::Serialization(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, err.to_string())
}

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
            .with_client_id("dreamwebkit-kafka-server")
            .with_security(KafkaSecurity::sasl_ssl(
                SaslMechanism::ScramSha512,
                username,
                password,
                ca_cert,
            ));
    }

    let brokers = env::var("KAFKA_BROKERS").unwrap_or_else(|_| "localhost:9092".to_owned());
    KafkaConfig::new(brokers).with_client_id("dreamwebkit-kafka-server")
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
    let default_topic = env::var("KAFKA_TOPIC").unwrap_or_else(|_| "demo-events".to_owned());

    let config = load_kafka_config();
    let admin = KafkaAdmin::new(&config)?;
    admin.create_topic(&default_topic, 1, 1).await?;

    let producer = KafkaProducer::new(&config)?;
    let state = AppState {
        producer,
        default_topic,
    };

    let app = Router::new()
        .route("/messages", post(publish_message))
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, brokers = config.brokers(), "kafka_server example listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = signal::ctrl_c().await;
            tracing::info!("shutting down kafka_server");
        })
        .await?;

    Ok(())
}
