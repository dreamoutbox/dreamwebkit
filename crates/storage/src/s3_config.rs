use std::env;
use std::fmt;

use crate::error::StorageError;

/// Configuration for an S3 or S3-compatible object storage bucket (for example AWS S3 or RustFS).
#[derive(Clone, PartialEq, Eq)]
pub struct S3Config {
    /// Optional custom S3 endpoint URL (for example `http://localhost:9000` for RustFS).
    /// When `None`, the standard AWS S3 endpoint for [`Self::region`] is used.
    pub endpoint: Option<String>,
    /// AWS signing region (for example `us-east-1`).
    pub region: String,
    /// Target S3 bucket name.
    pub bucket: String,
    /// Access key ID used to sign requests.
    pub access_key_id: String,
    /// Secret access key used to sign requests.
    pub secret_access_key: String,
    /// Use path-style addressing (`https://endpoint/bucket/key`) instead of virtual-host style.
    /// Defaults to `true` for compatibility with local and self-hosted S3 services such as RustFS.
    pub path_style: bool,
}

impl Default for S3Config {
    fn default() -> Self {
        Self {
            endpoint: None,
            region: "us-east-1".to_owned(),
            bucket: String::new(),
            access_key_id: String::new(),
            secret_access_key: String::new(),
            path_style: true,
        }
    }
}

impl fmt::Debug for S3Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("S3Config")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"[REDACTED]")
            .field("path_style", &self.path_style)
            .finish()
    }
}

impl S3Config {
    /// Creates a new [`S3Config`] with `path_style` enabled by default and no custom endpoint.
    #[must_use]
    pub fn new(
        region: impl Into<String>,
        bucket: impl Into<String>,
        access_key_id: impl Into<String>,
        secret_access_key: impl Into<String>,
    ) -> Self {
        Self {
            endpoint: None,
            region: region.into(),
            bucket: bucket.into(),
            access_key_id: access_key_id.into(),
            secret_access_key: secret_access_key.into(),
            path_style: true,
        }
    }

    /// Sets a custom S3-compatible endpoint URL (for example `http://localhost:9000`).
    #[must_use]
    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        let value = endpoint.into();
        self.endpoint = if value.trim().is_empty() {
            None
        } else {
            Some(value)
        };
        self
    }

    /// Configures whether path-style (`true`) or virtual-host-style (`false`) addressing is used.
    #[must_use]
    pub fn with_path_style(mut self, path_style: bool) -> Self {
        self.path_style = path_style;
        self
    }

    /// Builds an [`S3Config`] from environment variables.
    ///
    /// Reads:
    /// - `STORAGE_BUCKET` (required)
    /// - `STORAGE_REGION` (defaults to `us-east-1`)
    /// - `STORAGE_ENDPOINT` (optional)
    /// - `STORAGE_ACCESS_KEY_ID`, `RUSTFS_ACCESS_KEY`, or `AWS_ACCESS_KEY_ID` (required)
    /// - `STORAGE_SECRET_ACCESS_KEY`, `RUSTFS_SECRET_KEY`, or `AWS_SECRET_ACCESS_KEY` (required)
    /// - `STORAGE_PATH_STYLE` (optional boolean, defaults to `true`)
    pub fn from_env() -> Result<Self, StorageError> {
        let bucket = read_required_env(&["STORAGE_BUCKET"], "STORAGE_BUCKET")?;
        let region = read_first_env(&["STORAGE_REGION"]).unwrap_or_else(|| "us-east-1".to_owned());
        let endpoint = read_first_env(&["STORAGE_ENDPOINT"]);
        let access_key_id = read_required_env(
            &[
                "STORAGE_ACCESS_KEY_ID",
                "RUSTFS_ACCESS_KEY",
                "AWS_ACCESS_KEY_ID",
            ],
            "STORAGE_ACCESS_KEY_ID / RUSTFS_ACCESS_KEY",
        )?;
        let secret_access_key = read_required_env(
            &[
                "STORAGE_SECRET_ACCESS_KEY",
                "RUSTFS_SECRET_KEY",
                "AWS_SECRET_ACCESS_KEY",
            ],
            "STORAGE_SECRET_ACCESS_KEY / RUSTFS_SECRET_KEY",
        )?;

        let path_style = match read_first_env(&["STORAGE_PATH_STYLE"]) {
            Some(raw) => raw.parse::<bool>().map_err(|err| {
                StorageError::Config(format!("invalid STORAGE_PATH_STYLE `{raw}`: {err}"))
            })?,
            None => true,
        };

        Ok(Self {
            endpoint,
            region,
            bucket,
            access_key_id,
            secret_access_key,
            path_style,
        })
    }
}

fn read_first_env(keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Ok(value) = env::var(key)
            && !value.trim().is_empty()
        {
            return Some(value);
        }
    }
    None
}

fn read_required_env(keys: &[&str], label: &str) -> Result<String, StorageError> {
    read_first_env(keys)
        .ok_or_else(|| StorageError::Config(format!("environment variable {label} must be set")))
}
