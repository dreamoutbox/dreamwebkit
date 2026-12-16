# dreamwebkit-search

Reusable Elasticsearch 9 client built on the official `elasticsearch` crate (`rustls-tls`) with a synchronized `reqwest` fallback (`SearchService::raw_request`):

- Supports unauthenticated dev clusters as well as TLS + HTTP Basic or API key authentication with custom CA certificates.
- Typed full-text search, filters, sorting, highlighting, `search_after` cursor pagination, terms aggregations, and completion autocomplete.
- Index/alias management, document CRUD, bulk indexing, and zero-downtime alias-swapped reindexing.
