use thiserror::Error;

/// Errors returned by Elasticsearch configuration, indexing, and search operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SearchError {
    /// Invalid client configuration (malformed URL, invalid PEM certificate, etc.).
    #[error("invalid elasticsearch configuration: {0}")]
    InvalidConfig(String),

    /// Caller passed an invalid index name, document ID, or search parameter.
    #[error("invalid search request: {0}")]
    InvalidRequest(String),

    /// Error returned by the official `elasticsearch` client transport layer.
    #[error("elasticsearch client error: {0}")]
    Client(String),

    /// Error returned by the `reqwest` fallback HTTP client.
    #[error("elasticsearch http error: {0}")]
    Http(#[from] reqwest::Error),

    /// Non-2xx HTTP status returned by the Elasticsearch cluster.
    #[error("elasticsearch api error (status {status}): {body}")]
    Api {
        /// HTTP status code returned by Elasticsearch.
        status: u16,
        /// Raw response body returned by Elasticsearch.
        body: String,
    },

    /// JSON serialization or deserialization failure.
    #[error("elasticsearch json error: {0}")]
    Deserialize(#[from] serde_json::Error),

    /// Filesystem I/O error (for example reading a CA certificate PEM file).
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}
