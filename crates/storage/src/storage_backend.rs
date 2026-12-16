use crate::s3_config::S3Config;

/// Supported object storage backends for [`crate::StorageService`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StorageBackend {
    /// AWS S3 or any S3-compatible object store (such as RustFS).
    S3(S3Config),
}
