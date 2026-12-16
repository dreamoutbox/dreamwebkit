use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use reqwest::{Certificate, Client, Method};
use serde_json::Value;

use crate::{SearchAuth, SearchConfig, SearchError};

/// Thin `reqwest` HTTP helper mirroring [`crate::SearchConfig`] auth and TLS settings.
///
/// Used as an explicit fallback whenever an Elasticsearch 9 REST endpoint or option is not
/// exposed by the official `elasticsearch` crate.
#[derive(Clone)]
pub(crate) struct RawHttpClient {
    base_url: String,
    auth: SearchAuth,
    http: Client,
}

impl RawHttpClient {
    pub(crate) fn new(config: &SearchConfig) -> Result<Self, SearchError> {
        let mut builder = Client::builder();

        if let Some(pem) = &config.ca_cert_pem {
            let cert = Certificate::from_pem(pem).map_err(|err| {
                SearchError::InvalidConfig(format!("invalid CA certificate PEM: {err}"))
            })?;
            builder = builder.add_root_certificate(cert);
        }

        if config.accept_invalid_certs {
            builder = builder.danger_accept_invalid_certs(true);
        }

        let http = builder.build()?;
        let base_url = config.url.trim_end_matches('/').to_owned();

        Ok(Self {
            base_url,
            // Cloning auth config to apply matching headers on fallback HTTP requests.
            auth: config.auth.clone(),
            http,
        })
    }

    pub(crate) async fn send_json(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, SearchError> {
        let normalized_path = if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("/{path}")
        };
        let url = format!("{}{normalized_path}", self.base_url);

        let mut req = self.http.request(method, &url);
        req = apply_auth(req, &self.auth);

        if let Some(payload) = body {
            req = req.json(payload);
        }

        let response = req.send().await?;
        let status = response.status();
        let text = response.text().await?;

        if !status.is_success() {
            return Err(SearchError::Api {
                status: status.as_u16(),
                body: text,
            });
        }

        if text.trim().is_empty() {
            return Ok(Value::Null);
        }

        let parsed = serde_json::from_str::<Value>(&text)?;
        Ok(parsed)
    }
}

fn apply_auth(req: reqwest::RequestBuilder, auth: &SearchAuth) -> reqwest::RequestBuilder {
    match auth {
        SearchAuth::None => req,
        SearchAuth::Basic { username, password } => req.basic_auth(username, Some(password)),
        SearchAuth::ApiKey { id, api_key } => {
            let encoded = STANDARD.encode(format!("{id}:{api_key}"));
            req.header("Authorization", format!("ApiKey {encoded}"))
        }
        SearchAuth::EncodedApiKey(encoded) => {
            req.header("Authorization", format!("ApiKey {encoded}"))
        }
    }
}
