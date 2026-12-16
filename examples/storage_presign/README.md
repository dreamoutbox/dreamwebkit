# storage_presign example

Demonstrates generating S3-compatible presigned upload and download URLs with `dreamwebkit::storage` and Axum:

- `POST /files/presign-upload`: returns a JSON `PresignedRequest` (`method`, `url`, `headers`) for direct client `PUT` uploads.
- `GET /files/presign-download/{*path}`: returns a JSON `PresignedRequest` (`method`, `url`, `headers`) for direct client `GET` downloads.

## Run

Start RustFS (and initialize the `dreamwebkit` bucket) via Docker Compose, then run the example:

```bash
./scripts/compose-up.sh
cargo run --example storage_presign --features "storage,axum"
```

Request a presigned upload URL and upload a file directly to RustFS:

```bash
curl -s -X POST http://127.0.0.1:3000/files/presign-upload \
  -H "content-type: application/json" \
  -d '{"path":"demo/hello.txt","content_type":"text/plain","expires_in_secs":300}'
```

Use the returned `url` and `headers` (for example `content-type: text/plain`) with `curl -X PUT`:

```bash
curl -i -X PUT "<PRESIGNED_UPLOAD_URL>" \
  -H "content-type: text/plain" \
  --data-binary "hello from presigned upload"
```

Request a presigned download URL and fetch the uploaded object:

```bash
curl -s "http://127.0.0.1:3000/files/presign-download/demo/hello.txt?expires_in_secs=300"
curl -i "<PRESIGNED_DOWNLOAD_URL>"
```
