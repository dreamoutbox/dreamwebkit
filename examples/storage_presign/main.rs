use std::env;
use std::net::SocketAddr;
use std::time::Duration;

use anyhow::Result;
use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use dreamwebkit::storage::{
    PresignedRequest, S3Config, StorageBackend, StorageError, StorageService,
};
use http::StatusCode;
use serde::Deserialize;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    storage: StorageService,
}

#[derive(Deserialize)]
struct PresignUploadPayload {
    path: String,
    content_type: Option<String>,
    expires_in_secs: Option<u64>,
}

#[derive(Deserialize)]
struct PresignDownloadQuery {
    expires_in_secs: Option<u64>,
}

async fn presign_upload(
    State(state): State<AppState>,
    Json(payload): Json<PresignUploadPayload>,
) -> impl IntoResponse {
    let expires_in = Duration::from_secs(payload.expires_in_secs.unwrap_or(300));
    match state
        .storage
        .presign_upload(&payload.path, expires_in, payload.content_type.as_deref())
        .await
    {
        Ok(req) => (StatusCode::OK, Json(req)).into_response(),
        Err(err) => map_storage_error(err).into_response(),
    }
}

async fn presign_download(
    State(state): State<AppState>,
    Path(path): Path<String>,
    Query(query): Query<PresignDownloadQuery>,
) -> impl IntoResponse {
    let expires_in = Duration::from_secs(query.expires_in_secs.unwrap_or(300));
    match state.storage.presign_download(&path, expires_in).await {
        Ok(req) => (StatusCode::OK, Json::<PresignedRequest>(req)).into_response(),
        Err(err) => map_storage_error(err).into_response(),
    }
}

fn map_storage_error(err: StorageError) -> (StatusCode, String) {
    let status = match err {
        StorageError::Config(_) => StatusCode::BAD_REQUEST,
        StorageError::NotFound(_) => StatusCode::NOT_FOUND,
        StorageError::PermissionDenied(_) => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, err.to_string())
}

fn load_config() -> S3Config {
    if let Ok(config) = S3Config::from_env() {
        return config;
    }

    let endpoint =
        env::var("STORAGE_ENDPOINT").unwrap_or_else(|_| "http://localhost:9000".to_owned());
    let region = env::var("STORAGE_REGION").unwrap_or_else(|_| "us-east-1".to_owned());
    let bucket = env::var("STORAGE_BUCKET").unwrap_or_else(|_| "dreamwebkit".to_owned());
    let access_key = env::var("RUSTFS_ACCESS_KEY").unwrap_or_else(|_| "rustfs".to_owned());
    let secret_key =
        env::var("RUSTFS_SECRET_KEY").unwrap_or_else(|_| "dream_rustfs_pass".to_owned());

    S3Config::new(region, bucket, access_key, secret_key).with_endpoint(endpoint)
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

    let storage = StorageService::new(StorageBackend::S3(load_config()))?;
    let state = AppState { storage };

    let app = Router::new()
        .route("/files/presign-upload", post(presign_upload))
        .route("/files/presign-download/{*path}", get(presign_download))
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "storage_presign example listening");
    axum::serve(listener, app).await?;
    Ok(())
}
