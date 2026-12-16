# search_secure

Connects to the TLS-secured `elasticsearch-secure` service (`https://localhost:9201`) using HTTP Basic auth and the generated CA certificate, indexes a document, searches for it, and deletes the temporary index.

## Environment
- `ELASTICSEARCH_SECURE_URL` (default: `https://localhost:9201`)
- `ELASTIC_PASSWORD` (default: `dream_elastic_pass`)
- `ELASTICSEARCH_CA_CERT` (default: `.certs/elasticsearch/ca/ca.crt`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example search_secure --features search
```
