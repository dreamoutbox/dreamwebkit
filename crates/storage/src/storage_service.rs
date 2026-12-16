use std::fmt;
use std::time::Duration;

use opendal::Operator;
use opendal::services::S3;

use crate::error::StorageError;
use crate::presigned_request::PresignedRequest;
use crate::s3_config::S3Config;
use crate::storage_backend::StorageBackend;

/// High-level async object storage client and presigned URL generator backed by Apache OpenDAL.
#[derive(Clone)]
pub struct StorageService {
    operator: Operator,
}

impl fmt::Debug for StorageService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StorageService")
            .field("operator", &self.operator)
            .finish()
    }
}

impl StorageService {
    /// Constructs a [`StorageService`] for the given [`StorageBackend`].
    ///
    /// Validates required configuration fields such as bucket and region before initializing
    /// the underlying OpenDAL operator.
    pub fn new(backend: StorageBackend) -> Result<Self, StorageError> {
        match backend {
            StorageBackend::S3(config) => Self::from_s3_config(&config),
        }
    }

    fn from_s3_config(config: &S3Config) -> Result<Self, StorageError> {
        if config.bucket.trim().is_empty() {
            return Err(StorageError::Config(
                "S3 bucket name must not be empty".to_owned(),
            ));
        }
        if config.region.trim().is_empty() {
            return Err(StorageError::Config(
                "S3 region must not be empty".to_owned(),
            ));
        }

        let mut builder = S3::default()
            .bucket(&config.bucket)
            .region(&config.region)
            .access_key_id(&config.access_key_id)
            .secret_access_key(&config.secret_access_key);

        if let Some(endpoint) = config.endpoint.as_deref() {
            if endpoint.trim().is_empty() {
                return Err(StorageError::Config(
                    "S3 endpoint must not be empty when provided".to_owned(),
                ));
            }
            builder = builder.endpoint(endpoint);
        }

        if !config.path_style {
            builder = builder.enable_virtual_host_style();
        }

        if !config.access_key_id.is_empty() && !config.secret_access_key.is_empty() {
            builder = builder.disable_config_load();
        }

        let operator = Operator::new(builder)?.finish();
        Ok(Self { operator })
    }

    /// Generates a presigned HTTP `PUT` request allowing direct client upload to `path`.
    ///
    /// When `content_type` is provided, the `Content-Type` header is included in the signature
    /// and returned in [`PresignedRequest::headers`]; the uploader must send the same header.
    pub async fn presign_upload(
        &self,
        path: &str,
        expires_in: Duration,
        content_type: Option<&str>,
    ) -> Result<PresignedRequest, StorageError> {
        validate_path(path)?;
        validate_expiry(expires_in)?;

        tracing::debug!(path, ?expires_in, ?content_type, "presigning upload");

        let raw = match content_type {
            Some(ct) => {
                self.operator
                    .presign_write_with(path, expires_in)
                    .content_type(ct)
                    .await
            }
            None => self.operator.presign_write(path, expires_in).await,
        }
        .map_err(|err| StorageError::Presign(err.to_string()))?;

        PresignedRequest::from_opendal(raw)
    }

    /// Generates a presigned HTTP `GET` request allowing direct client download from `path`.
    pub async fn presign_download(
        &self,
        path: &str,
        expires_in: Duration,
    ) -> Result<PresignedRequest, StorageError> {
        validate_path(path)?;
        validate_expiry(expires_in)?;

        tracing::debug!(path, ?expires_in, "presigning download");

        let raw = self
            .operator
            .presign_read(path, expires_in)
            .await
            .map_err(|err| StorageError::Presign(err.to_string()))?;

        PresignedRequest::from_opendal(raw)
    }

    /// Uploads `bytes` to `path`, optionally setting the object's `Content-Type` metadata.
    pub async fn put(
        &self,
        path: &str,
        bytes: impl Into<Vec<u8>>,
        content_type: Option<&str>,
    ) -> Result<(), StorageError> {
        validate_path(path)?;
        let payload = bytes.into();

        tracing::debug!(
            path,
            len = payload.len(),
            ?content_type,
            "writing storage object"
        );

        match content_type {
            Some(ct) => {
                self.operator
                    .write_with(path, payload)
                    .content_type(ct)
                    .await?;
            }
            None => {
                self.operator.write(path, payload).await?;
            }
        }

        Ok(())
    }

    /// Downloads the full object payload stored at `path`.
    ///
    /// Returns [`StorageError::NotFound`] if the object does not exist.
    pub async fn get(&self, path: &str) -> Result<Vec<u8>, StorageError> {
        validate_path(path)?;
        tracing::debug!(path, "reading storage object");

        let buffer = self.operator.read(path).await?;
        Ok(buffer.to_vec())
    }

    /// Deletes the object at `path`.
    pub async fn delete(&self, path: &str) -> Result<(), StorageError> {
        validate_path(path)?;
        tracing::debug!(path, "deleting storage object");

        self.operator.delete(path).await?;
        Ok(())
    }

    /// Returns `true` if an object currently exists at `path`.
    pub async fn exists(&self, path: &str) -> Result<bool, StorageError> {
        validate_path(path)?;
        tracing::debug!(path, "checking storage object existence");

        Ok(self.operator.exists(path).await?)
    }
}

fn validate_path(path: &str) -> Result<(), StorageError> {
    if path.trim().is_empty() {
        return Err(StorageError::Config(
            "storage object path must not be empty".to_owned(),
        ));
    }
    Ok(())
}

fn validate_expiry(expires_in: Duration) -> Result<(), StorageError> {
    if expires_in.is_zero() {
        return Err(StorageError::Config(
            "presigned URL expiration duration must be greater than zero".to_owned(),
        ));
    }
    Ok(())
}
