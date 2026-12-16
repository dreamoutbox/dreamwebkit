use std::fs;
use std::path::Path;

use crate::SearchAuth;
use crate::SearchError;

/// Configuration for building a [`crate::SearchService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchConfig {
    /// Base URL of the Elasticsearch node (for example `"http://localhost:9200"` or `"https://localhost:9201"`).
    pub url: String,
    /// Authentication mode (none, basic auth, or API key).
    pub auth: SearchAuth,
    /// Optional PEM-encoded CA certificate used to verify self-signed cluster TLS certificates.
    pub ca_cert_pem: Option<Vec<u8>>,
    /// When `true`, skips TLS certificate verification (use only for local development).
    pub accept_invalid_certs: bool,
}

impl SearchConfig {
    /// Creates a [`SearchConfig`] targeting `url` with no auth and standard TLS verification.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            auth: SearchAuth::None,
            ca_cert_pem: None,
            accept_invalid_certs: false,
        }
    }

    /// Configures HTTP Basic authentication.
    #[must_use]
    pub fn with_basic_auth(
        mut self,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        self.auth = SearchAuth::Basic {
            username: username.into(),
            password: password.into(),
        };
        self
    }

    /// Configures API key authentication from an `(id, api_key)` pair.
    #[must_use]
    pub fn with_api_key(mut self, id: impl Into<String>, api_key: impl Into<String>) -> Self {
        self.auth = SearchAuth::ApiKey {
            id: id.into(),
            api_key: api_key.into(),
        };
        self
    }

    /// Configures API key authentication from an already Base64-encoded key string.
    #[must_use]
    pub fn with_encoded_api_key(mut self, encoded: impl Into<String>) -> Self {
        self.auth = SearchAuth::EncodedApiKey(encoded.into());
        self
    }

    /// Attaches raw PEM bytes of a custom CA certificate for TLS verification.
    #[must_use]
    pub fn with_ca_cert_pem(mut self, pem: Vec<u8>) -> Self {
        self.ca_cert_pem = Some(pem);
        self
    }

    /// Reads a PEM-encoded CA certificate from `path` on disk.
    pub fn with_ca_cert_file(mut self, path: impl AsRef<Path>) -> Result<Self, SearchError> {
        let pem = fs::read(path)?;
        self.ca_cert_pem = Some(pem);
        Ok(self)
    }

    /// Enables or disables skipping TLS certificate verification.
    #[must_use]
    pub const fn with_accept_invalid_certs(mut self, accept: bool) -> Self {
        self.accept_invalid_certs = accept;
        self
    }
}
