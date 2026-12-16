# dreamwebkit-storage

S3-compatible object storage abstraction and presigned URL generator built on Apache OpenDAL (`opendal`).

## Features

- `StorageService`: async `put`, `get`, `delete`, `exists`, `presign_upload`, and `presign_download`.
- `StorageBackend::S3(S3Config)`: supports both AWS S3 (virtual-host or path style) and local/self-hosted S3-compatible stores such as RustFS.
- `PresignedRequest`: `serde`-serializable (`method`, `url`, `headers`) so Axum endpoints can return presigned upload/download instructions directly as JSON.
- `StorageError`: typed errors (`Config`, `NotFound`, `PermissionDenied`, `Presign`, `Backend`).

## Quick Example

```rust,no_run
use std::time::Duration;

use dreamwebkit_storage::{S3Config, StorageBackend, StorageService};

# async fn run() -> Result<(), dreamwebkit_storage::StorageError> {
let config = S3Config::new("us-east-1", "dreamwebkit", "rustfs", "dream_rustfs_pass")
    .with_endpoint("http://localhost:9000");

let storage = StorageService::new(StorageBackend::S3(config))?;
storage.put("hello.txt", b"hello rustfs".to_vec(), Some("text/plain")).await?;

let download = storage.presign_download("hello.txt", Duration::from_secs(300)).await?;
println!("{} {}", download.method, download.url);
# Ok(())
# }
```
