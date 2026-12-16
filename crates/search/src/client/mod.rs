//! Elasticsearch client wrapper and `reqwest` fallback transport.

mod raw_http_client;
mod search_service;

pub use search_service::SearchService;
