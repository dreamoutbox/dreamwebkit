//! Reusable S3-compatible object storage service and presigned URL generator built on Apache OpenDAL.

mod error;
mod presigned_request;
mod s3_config;
mod storage_backend;
mod storage_service;

pub use error::StorageError;
pub use presigned_request::PresignedRequest;
pub use s3_config::S3Config;
pub use storage_backend::StorageBackend;
pub use storage_service::StorageService;
