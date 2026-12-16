use opendal::ErrorKind;
use thiserror::Error;

/// Errors returned when configuring or performing object storage operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum StorageError {
    /// Invalid storage configuration (for example missing bucket, region, or invalid argument).
    #[error("invalid storage configuration: {0}")]
    Config(String),

    /// The requested object was not found at the specified path.
    #[error("object not found: {0}")]
    NotFound(String),

    /// Access to the requested bucket or object was denied.
    #[error("storage permission denied: {0}")]
    PermissionDenied(String),

    /// Generating a presigned upload or download request failed.
    #[error("failed to presign storage request: {0}")]
    Presign(String),

    /// Unexpected error returned by the underlying storage backend.
    #[error("storage backend error: {0}")]
    Backend(String),
}

impl From<opendal::Error> for StorageError {
    fn from(err: opendal::Error) -> Self {
        match err.kind() {
            ErrorKind::ConfigInvalid => Self::Config(err.to_string()),
            ErrorKind::NotFound => Self::NotFound(err.to_string()),
            ErrorKind::PermissionDenied => Self::PermissionDenied(err.to_string()),
            _ => Self::Backend(err.to_string()),
        }
    }
}
