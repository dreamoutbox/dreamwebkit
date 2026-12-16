//! Elasticsearch connection, authentication, and TLS configuration.

mod search_auth;
mod search_config;

pub use search_auth::SearchAuth;
pub use search_config::SearchConfig;
