use std::fmt;

use elasticsearch::auth::Credentials;
use elasticsearch::cert::{Certificate, CertificateValidation};
use elasticsearch::http::transport::{SingleNodeConnectionPool, TransportBuilder};
use elasticsearch::{Elasticsearch, SearchParts};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::client::raw_http_client::RawHttpClient;
use crate::{SearchAuth, SearchConfig, SearchError, SearchRequest, SearchResponse};

/// High-level Elasticsearch client backed by the official `elasticsearch` crate with a
/// synchronized `reqwest` fallback for raw or ES 9-specific REST calls.
///
/// # Elasticsearch 9 Compatibility & `reqwest` Fallback
///
/// Most operations delegate to the official `elasticsearch` crate (`9.1.0-alpha.1` with
/// `rustls-tls`). Because pre-release clients can occasionally omit newer ES 9 endpoints or
/// parameters, [`SearchService`] keeps an internal `reqwest` client configured with the exact
/// same URL, authentication, and TLS/CA settings, exposed via [`SearchService::raw_request`].
#[derive(Clone)]
pub struct SearchService {
    client: Elasticsearch,
    raw_http: RawHttpClient,
    url: String,
}

impl SearchService {
    /// Builds a [`SearchService`] from `config` (supporting unauthenticated dev clusters as well
    /// as Basic/API-key auth with custom CA certificates or relaxed TLS verification).
    pub fn new(config: &SearchConfig) -> Result<Self, SearchError> {
        let parsed_url = Url::parse(&config.url).map_err(|err| {
            SearchError::InvalidConfig(format!("invalid elasticsearch url '{}': {err}", config.url))
        })?;

        let pool = SingleNodeConnectionPool::new(parsed_url);
        let mut builder = TransportBuilder::new(pool).disable_proxy();

        match &config.auth {
            SearchAuth::None => {}
            SearchAuth::Basic { username, password } => {
                // Cloning credentials to satisfy elasticsearch crate's owned Credentials::Basic.
                builder = builder.auth(Credentials::Basic(username.clone(), password.clone()));
            }
            SearchAuth::ApiKey { id, api_key } => {
                builder = builder.auth(Credentials::ApiKey(id.clone(), api_key.clone()));
            }
            SearchAuth::EncodedApiKey(encoded) => {
                builder = builder.auth(Credentials::EncodedApiKey(encoded.clone()));
            }
        }

        if config.accept_invalid_certs {
            builder = builder.cert_validation(CertificateValidation::None);
        } else if let Some(pem) = &config.ca_cert_pem {
            let cert = Certificate::from_pem(pem).map_err(|err| {
                SearchError::InvalidConfig(format!("invalid CA certificate PEM: {err}"))
            })?;
            builder = builder.cert_validation(CertificateValidation::Full(cert));
        }

        let transport = builder
            .build()
            .map_err(|err| SearchError::Client(err.to_string()))?;
        let client = Elasticsearch::new(transport);
        let raw_http = RawHttpClient::new(config)?;

        Ok(Self {
            client,
            raw_http,
            // Cloning URL string solely for Debug/tracing diagnostics.
            url: config.url.clone(),
        })
    }

    /// Checks connectivity and authentication against the cluster (`HEAD /`).
    pub async fn ping(&self) -> Result<(), SearchError> {
        let response = self
            .client
            .ping()
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let status = response.status_code();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(SearchError::Api {
                status: status.as_u16(),
                body,
            });
        }
        Ok(())
    }

    /// Executes a typed search query against `index` and deserializes each hit's `_source` into `T`.
    pub async fn search<T: DeserializeOwned>(
        &self,
        index: &str,
        request: &SearchRequest,
    ) -> Result<SearchResponse<T>, SearchError> {
        validate_index_name(index)?;

        let body = request.to_es_body();
        let response = self
            .client
            .search(SearchParts::Index(&[index]))
            .body(&body)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let status = response.status_code();
        if !status.is_success() {
            let err_body = response.text().await.unwrap_or_default();
            return Err(SearchError::Api {
                status: status.as_u16(),
                body: err_body,
            });
        }

        let raw_json: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        SearchResponse::from_es_json(raw_json)
    }

    /// Sends a raw JSON REST request using the `reqwest` fallback client with identical auth/TLS.
    ///
    /// Use this escape hatch for Elasticsearch 9 endpoints not yet wrapped by typed helpers.
    pub async fn raw_request(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, SearchError> {
        self.raw_http.send_json(method, path, body).await
    }
}

impl fmt::Debug for SearchService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SearchService")
            .field("url", &self.url)
            .finish()
    }
}

fn validate_index_name(index: &str) -> Result<(), SearchError> {
    if index.trim().is_empty() {
        return Err(SearchError::InvalidRequest(
            "index name must not be empty".to_owned(),
        ));
    }
    Ok(())
}
