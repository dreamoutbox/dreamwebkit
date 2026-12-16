use std::fmt;

/// Authentication strategy for connecting to an Elasticsearch cluster.
#[derive(Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SearchAuth {
    /// Unauthenticated connection (for local development clusters with security disabled).
    #[default]
    None,
    /// HTTP Basic authentication (`elastic` username and password).
    Basic {
        /// Elasticsearch username.
        username: String,
        /// Elasticsearch password.
        password: String,
    },
    /// Elasticsearch API key specified as separate `id` and `api_key` strings.
    ApiKey {
        /// API key identifier.
        id: String,
        /// API key secret.
        api_key: String,
    },
    /// Pre-encoded Base64 Elasticsearch API key string.
    EncodedApiKey(String),
}

impl fmt::Debug for SearchAuth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => formatter.write_str("SearchAuth::None"),
            Self::Basic { username, .. } => formatter
                .debug_struct("SearchAuth::Basic")
                .field("username", username)
                .field("password", &"[REDACTED]")
                .finish(),
            Self::ApiKey { id, .. } => formatter
                .debug_struct("SearchAuth::ApiKey")
                .field("id", id)
                .field("api_key", &"[REDACTED]")
                .finish(),
            Self::EncodedApiKey(_) => formatter.write_str("SearchAuth::EncodedApiKey([REDACTED])"),
        }
    }
}
