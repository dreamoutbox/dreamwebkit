#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::time::Duration;

use dreamwebkit_storage::{S3Config, StorageBackend, StorageError, StorageService};
use reqwest::Method;
use tokio::time::sleep;
use uuid::Uuid;

fn test_config() -> S3Config {
    let endpoint =
        env::var("STORAGE_ENDPOINT").unwrap_or_else(|_| "http://localhost:9000".to_owned());
    let region = env::var("STORAGE_REGION").unwrap_or_else(|_| "us-east-1".to_owned());
    let bucket = env::var("STORAGE_BUCKET").unwrap_or_else(|_| "dreamwebkit".to_owned());
    let access_key = env::var("RUSTFS_ACCESS_KEY").unwrap_or_else(|_| "rustfs".to_owned());
    let secret_key =
        env::var("RUSTFS_SECRET_KEY").unwrap_or_else(|_| "dream_rustfs_pass".to_owned());

    S3Config::new(region, bucket, access_key, secret_key).with_endpoint(endpoint)
}

fn build_service() -> StorageService {
    StorageService::new(StorageBackend::S3(test_config()))
        .expect("S3 test configuration should construct StorageService")
}

fn unique_key(name: &str) -> String {
    format!("tests/{}/{name}", Uuid::new_v4())
}

#[tokio::test]
async fn put_exists_get_delete_and_not_found() {
    let storage = build_service();
    let key = unique_key("lifecycle.txt");
    let payload = b"dreamwebkit storage payload".to_vec();

    assert!(
        !storage.exists(&key).await.expect("exists check succeeds"),
        "fresh unique key should not exist before put"
    );

    let missing_err = storage
        .get(&key)
        .await
        .expect_err("get on nonexistent object should fail");
    assert!(
        matches!(missing_err, StorageError::NotFound(_)),
        "expected StorageError::NotFound, got {missing_err:?}"
    );

    storage
        .put(&key, payload.clone(), Some("text/plain"))
        .await
        .expect("put succeeds");

    assert!(
        storage.exists(&key).await.expect("exists check succeeds"),
        "object should exist after put"
    );

    let fetched = storage.get(&key).await.expect("get after put succeeds");
    assert_eq!(fetched, payload);

    storage.delete(&key).await.expect("delete succeeds");

    assert!(
        !storage.exists(&key).await.expect("exists check succeeds"),
        "object should not exist after delete"
    );

    let deleted_err = storage
        .get(&key)
        .await
        .expect_err("get after delete should return NotFound");
    assert!(
        matches!(deleted_err, StorageError::NotFound(_)),
        "expected StorageError::NotFound after delete, got {deleted_err:?}"
    );
}

#[tokio::test]
async fn presign_upload_and_download_roundtrip() {
    let storage = build_service();
    let key = unique_key("presigned.txt");
    let payload = b"presigned upload and download body";

    let upload_req = storage
        .presign_upload(&key, Duration::from_secs(60), Some("text/plain"))
        .await
        .expect("presign_upload succeeds");
    assert_eq!(upload_req.method, "PUT");

    let client = reqwest::Client::new();
    let method = Method::from_bytes(upload_req.method.as_bytes()).expect("valid HTTP method");
    let mut put_builder = client
        .request(method, &upload_req.url)
        .body(payload.to_vec());
    for (name, value) in &upload_req.headers {
        put_builder = put_builder.header(name.as_str(), value.as_str());
    }

    let put_resp = put_builder
        .send()
        .await
        .expect("presigned PUT HTTP request succeeds");
    let put_status = put_resp.status();
    let put_body = put_resp.text().await.unwrap_or_default();
    assert!(
        put_status.is_success(),
        "presigned PUT failed with status {put_status}: {put_body}"
    );

    assert!(
        storage.exists(&key).await.expect("exists check succeeds"),
        "object should exist after presigned PUT"
    );
    let stored = storage
        .get(&key)
        .await
        .expect("get after presigned PUT succeeds");
    assert_eq!(stored, payload);

    let download_req = storage
        .presign_download(&key, Duration::from_secs(60))
        .await
        .expect("presign_download succeeds");
    assert_eq!(download_req.method, "GET");

    let get_method = Method::from_bytes(download_req.method.as_bytes()).expect("valid HTTP method");
    let mut get_builder = client.request(get_method, &download_req.url);
    for (name, value) in &download_req.headers {
        get_builder = get_builder.header(name.as_str(), value.as_str());
    }

    let get_resp = get_builder
        .send()
        .await
        .expect("presigned GET HTTP request succeeds");
    let get_status = get_resp.status();
    let downloaded = get_resp.bytes().await.expect("read download body");
    assert!(
        get_status.is_success(),
        "presigned GET failed with status {get_status}"
    );
    assert_eq!(downloaded.as_ref(), payload);

    storage.delete(&key).await.expect("cleanup delete succeeds");
}

#[tokio::test]
async fn presign_download_expires_after_ttl() {
    let storage = build_service();
    let key = unique_key("expiring.bin");
    let payload = b"short-lived content".to_vec();

    storage
        .put(&key, payload, Some("application/octet-stream"))
        .await
        .expect("put succeeds");

    let expired_req = storage
        .presign_download(&key, Duration::from_secs(1))
        .await
        .expect("presign_download with 1s TTL succeeds");

    // Sleep past whole-second X-Amz-Expires=1 boundary.
    sleep(Duration::from_secs(3)).await;

    let client = reqwest::Client::new();
    let method = Method::from_bytes(expired_req.method.as_bytes()).expect("valid HTTP method");
    let mut builder = client.request(method, &expired_req.url);
    for (name, value) in &expired_req.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }

    let resp = builder
        .send()
        .await
        .expect("expired presigned GET request completes");
    let status = resp.status();
    assert!(
        status.is_client_error(),
        "expected 4xx rejection for expired presigned URL, got {status}"
    );

    storage.delete(&key).await.expect("cleanup delete succeeds");
}

#[tokio::test]
async fn config_and_argument_validation() {
    let empty_bucket = S3Config::new("us-east-1", "", "rustfs", "dream_rustfs_pass");
    let err = StorageService::new(StorageBackend::S3(empty_bucket))
        .expect_err("empty bucket should fail");
    assert!(matches!(err, StorageError::Config(_)));

    let empty_region = S3Config::new("", "dreamwebkit", "rustfs", "dream_rustfs_pass");
    let err = StorageService::new(StorageBackend::S3(empty_region))
        .expect_err("empty region should fail");
    assert!(matches!(err, StorageError::Config(_)));

    let storage = build_service();
    let err = storage
        .presign_upload("", Duration::from_secs(10), None)
        .await
        .expect_err("empty path should fail");
    assert!(matches!(err, StorageError::Config(_)));

    let err = storage
        .presign_download("ok.txt", Duration::ZERO)
        .await
        .expect_err("zero expiry should fail");
    assert!(matches!(err, StorageError::Config(_)));
}
