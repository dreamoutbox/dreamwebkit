# search_basic

Connects to the local unauthenticated dev Elasticsearch service, creates an index, bulk-indexes documents, runs filtered/highlighted search with terms aggregations and autocomplete suggestions, and cleans up.

## Environment
- `ELASTICSEARCH_URL` (default: `http://localhost:9200`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example search_basic --features search
```
