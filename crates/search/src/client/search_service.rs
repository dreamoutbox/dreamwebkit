use std::fmt;
use std::future::Future;

use elasticsearch::auth::Credentials;
use elasticsearch::cert::{Certificate, CertificateValidation};
use elasticsearch::http::request::JsonBody;
use elasticsearch::http::transport::{SingleNodeConnectionPool, TransportBuilder};
use elasticsearch::indices::{
    IndicesCreateParts, IndicesDeleteParts, IndicesExistsParts, IndicesGetAliasParts,
    IndicesRefreshParts,
};
use elasticsearch::{
    BulkParts, DeleteParts, Elasticsearch, GetParts, IndexParts, SearchParts, UpdateParts,
};
use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use url::Url;

use crate::client::raw_http_client::RawHttpClient;
use crate::{
    AliasAction, BulkDocument, BulkIndexReport, IndexDefinition, ReindexReport, SearchAuth,
    SearchConfig, SearchError, SearchRequest, SearchResponse, SuggestOption, SuggestRequest,
};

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
        ensure_success(response).await?;
        Ok(())
    }

    /// Creates an index with optional settings, mappings, and initial aliases.
    pub async fn create_index(
        &self,
        index: &str,
        definition: Option<&IndexDefinition>,
    ) -> Result<(), SearchError> {
        validate_index_name(index)?;

        let body = definition.map_or_else(|| json!({}), IndexDefinition::to_es_body);
        let response = self
            .client
            .indices()
            .create(IndicesCreateParts::Index(index))
            .body(&body)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        ensure_success(response).await?;
        tracing::info!(index, "created elasticsearch index");
        Ok(())
    }

    /// Deletes an index, returning `Ok(true)` if it existed and was deleted, or `Ok(false)` on 404.
    pub async fn delete_index(&self, index: &str) -> Result<bool, SearchError> {
        validate_index_name(index)?;

        let response = self
            .client
            .indices()
            .delete(IndicesDeleteParts::Index(&[index]))
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let status = response.status_code();
        if status.as_u16() == 404 {
            return Ok(false);
        }
        ensure_success(response).await?;
        Ok(true)
    }

    /// Returns `true` if `index` (or alias) exists on the cluster.
    pub async fn index_exists(&self, index: &str) -> Result<bool, SearchError> {
        validate_index_name(index)?;

        let response = self
            .client
            .indices()
            .exists(IndicesExistsParts::Index(&[index]))
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let status = response.status_code().as_u16();
        match status {
            200 => Ok(true),
            404 => Ok(false),
            _ => {
                let body = response.text().await.unwrap_or_default();
                Err(SearchError::Api { status, body })
            }
        }
    }

    /// Lists backing index names currently pointed to by `alias` (empty if alias does not exist).
    pub async fn get_alias_indices(&self, alias: &str) -> Result<Vec<String>, SearchError> {
        validate_index_name(alias)?;

        let response = self
            .client
            .indices()
            .get_alias(IndicesGetAliasParts::Name(&[alias]))
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        if response.status_code().as_u16() == 404 {
            return Ok(Vec::new());
        }

        let response = ensure_success(response).await?;
        let body: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let Some(map) = body.as_object() else {
            return Ok(Vec::new());
        };
        Ok(map.keys().cloned().collect())
    }

    /// Executes atomic alias additions/removals (`POST /_aliases`).
    pub async fn update_aliases(&self, actions: &[AliasAction]) -> Result<(), SearchError> {
        if actions.is_empty() {
            return Ok(());
        }
        let body = json!({
            "actions": actions.iter().map(AliasAction::to_es_json).collect::<Vec<_>>()
        });

        let response = self
            .client
            .indices()
            .update_aliases()
            .body(&body)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;
        ensure_success(response).await?;
        Ok(())
    }

    /// Atomically points `alias` to `new_index` while removing `alias` from `old_indices`.
    pub async fn swap_alias(
        &self,
        alias: &str,
        new_index: &str,
        old_indices: &[&str],
    ) -> Result<(), SearchError> {
        validate_index_name(alias)?;
        validate_index_name(new_index)?;

        let mut actions = Vec::with_capacity(old_indices.len() + 1);
        for &old in old_indices {
            if old != new_index {
                actions.push(AliasAction::remove(old, alias));
            }
        }
        actions.push(AliasAction::add(new_index, alias));
        self.update_aliases(&actions).await
    }

    /// Refreshes `index` so recently written documents are immediately searchable.
    pub async fn refresh(&self, index: &str) -> Result<(), SearchError> {
        validate_index_name(index)?;

        let response = self
            .client
            .indices()
            .refresh(IndicesRefreshParts::Index(&[index]))
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;
        ensure_success(response).await?;
        Ok(())
    }

    /// Indexes (creates or replaces) a single document and returns its assigned `_id`.
    pub async fn index_document<T: Serialize>(
        &self,
        index: &str,
        id: Option<&str>,
        document: &T,
    ) -> Result<String, SearchError> {
        validate_index_name(index)?;

        let parts = match id {
            Some(doc_id) if !doc_id.trim().is_empty() => IndexParts::IndexId(index, doc_id),
            _ => IndexParts::Index(index),
        };

        let response = self
            .client
            .index(parts)
            .body(document)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;
        let response = ensure_success(response).await?;

        let raw: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;
        let assigned_id = raw
            .get("_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| id.map(ToOwned::to_owned))
            .unwrap_or_default();

        Ok(assigned_id)
    }

    /// Fetches a document by `id`, returning `Ok(None)` when the document does not exist (404).
    pub async fn get_document<T: DeserializeOwned>(
        &self,
        index: &str,
        id: &str,
    ) -> Result<Option<T>, SearchError> {
        validate_index_name(index)?;
        validate_doc_id(id)?;

        let response = self
            .client
            .get(GetParts::IndexId(index, id))
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        if response.status_code().as_u16() == 404 {
            return Ok(None);
        }

        let response = ensure_success(response).await?;
        let raw: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        if raw.get("found").and_then(Value::as_bool) == Some(false) {
            return Ok(None);
        }
        let Some(source) = raw.get("_source") else {
            return Ok(None);
        };

        let parsed: T = serde_json::from_value(source.clone())?;
        Ok(Some(parsed))
    }

    /// Applies a partial document update (`POST /{index}/_update/{id}` with `{"doc": ...}`).
    pub async fn update_document<T: Serialize>(
        &self,
        index: &str,
        id: &str,
        partial_doc: &T,
    ) -> Result<(), SearchError> {
        validate_index_name(index)?;
        validate_doc_id(id)?;

        let body = json!({ "doc": partial_doc });
        let response = self
            .client
            .update(UpdateParts::IndexId(index, id))
            .body(&body)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        ensure_success(response).await?;
        Ok(())
    }

    /// Deletes a document by `id`, returning `Ok(true)` if deleted or `Ok(false)` on 404.
    pub async fn delete_document(&self, index: &str, id: &str) -> Result<bool, SearchError> {
        validate_index_name(index)?;
        validate_doc_id(id)?;

        let response = self
            .client
            .delete(DeleteParts::IndexId(index, id))
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        if response.status_code().as_u16() == 404 {
            return Ok(false);
        }
        ensure_success(response).await?;
        Ok(true)
    }

    /// Bulk-indexes a batch of documents into `index` using Elasticsearch's `_bulk` NDJSON API.
    pub async fn bulk_index<T: Serialize>(
        &self,
        index: &str,
        documents: &[BulkDocument<T>],
    ) -> Result<BulkIndexReport, SearchError> {
        validate_index_name(index)?;
        if documents.is_empty() {
            return Ok(BulkIndexReport::default());
        }

        let mut operations: Vec<JsonBody<Value>> = Vec::with_capacity(documents.len() * 2);
        for item in documents {
            let meta = match &item.id {
                Some(doc_id) if !doc_id.trim().is_empty() => {
                    json!({ "index": { "_index": index, "_id": doc_id } })
                }
                _ => json!({ "index": { "_index": index } }),
            };
            let source = serde_json::to_value(&item.document)?;
            operations.push(meta.into());
            operations.push(source.into());
        }

        let response = self
            .client
            .bulk(BulkParts::Index(index))
            .body(operations)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let response = ensure_success(response).await?;
        let raw: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        Ok(parse_bulk_report(&raw))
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

        let response = ensure_success(response).await?;
        let raw_json: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        SearchResponse::from_es_json(raw_json)
    }

    /// Runs an autocomplete completion-suggester query against a `completion`-mapped field.
    pub async fn suggest(
        &self,
        index: &str,
        request: &SuggestRequest,
    ) -> Result<Vec<SuggestOption>, SearchError> {
        validate_index_name(index)?;
        if request.field.trim().is_empty() {
            return Err(SearchError::InvalidRequest(
                "suggest field must not be empty".to_owned(),
            ));
        }

        let body = request.to_es_body();
        let response = self
            .client
            .search(SearchParts::Index(&[index]))
            .body(&body)
            .send()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        let response = ensure_success(response).await?;
        let raw: Value = response
            .json()
            .await
            .map_err(|err| SearchError::Client(err.to_string()))?;

        Ok(parse_suggest_options(&raw))
    }

    /// Zero-downtime reindex helper (ideal for syncing rows from PostgreSQL).
    ///
    /// Creates `target_index` with `definition`, pulls batches from `fetch_next_batch` until
    /// it returns an empty `Vec`, bulk-indexes each batch, refreshes `target_index`, and
    /// atomically swaps `alias` from any previous backing indices to `target_index`.
    ///
    /// # PostgreSQL Keyset Pagination Pattern
    ///
    /// ```ignore
    /// let mut last_id: i64 = 0;
    /// let report = search.reindex_from_batches(
    ///     "products",
    ///     "products_v2",
    ///     Some(&definition),
    ///     || {
    ///         let cursor = last_id;
    ///         async move {
    ///             // SELECT id, title, category FROM products WHERE id > $1 ORDER BY id LIMIT 500
    ///             Ok(batch_docs)
    ///         }
    ///     },
    /// ).await?;
    /// ```
    pub async fn reindex_from_batches<T, F, Fut>(
        &self,
        alias: &str,
        target_index: &str,
        definition: Option<&IndexDefinition>,
        mut fetch_next_batch: F,
    ) -> Result<ReindexReport, SearchError>
    where
        T: Serialize,
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<Vec<BulkDocument<T>>, SearchError>>,
    {
        validate_index_name(alias)?;
        validate_index_name(target_index)?;

        let old_indices = self.get_alias_indices(alias).await?;
        self.create_index(target_index, definition).await?;

        let mut total_indexed = 0usize;
        let mut total_failed = 0usize;
        let mut batches = 0usize;

        loop {
            let batch = fetch_next_batch().await?;
            if batch.is_empty() {
                break;
            }
            let batch_report = self.bulk_index(target_index, &batch).await?;
            total_indexed += batch_report.indexed;
            total_failed += batch_report.failed;
            batches += 1;
        }

        self.refresh(target_index).await?;
        let old_refs: Vec<&str> = old_indices.iter().map(String::as_str).collect();
        self.swap_alias(alias, target_index, &old_refs).await?;

        tracing::info!(
            alias,
            target_index,
            total_indexed,
            total_failed,
            batches,
            "completed zero-downtime reindex and alias swap"
        );

        Ok(ReindexReport {
            target_index: target_index.to_owned(),
            alias: alias.to_owned(),
            total_indexed,
            total_failed,
            batches,
        })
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

async fn ensure_success(
    response: elasticsearch::http::response::Response,
) -> Result<elasticsearch::http::response::Response, SearchError> {
    let status = response.status_code();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    Err(SearchError::Api {
        status: status.as_u16(),
        body,
    })
}

fn parse_bulk_report(raw: &Value) -> BulkIndexReport {
    let mut report = BulkIndexReport::default();
    let Some(items) = raw.get("items").and_then(Value::as_array) else {
        return report;
    };

    for item in items {
        let Some(action_obj) = item.as_object().and_then(|map| map.values().next()) else {
            continue;
        };
        if let Some(err) = action_obj.get("error") {
            report.failed += 1;
            report.errors.push(err.to_string());
        } else {
            report.indexed += 1;
        }
    }

    report
}

fn parse_suggest_options(raw: &Value) -> Vec<SuggestOption> {
    let Some(entries) = raw
        .get("suggest")
        .and_then(|s| s.get("autocomplete"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    let mut results = Vec::new();
    for entry in entries {
        let Some(options) = entry.get("options").and_then(Value::as_array) else {
            continue;
        };
        for opt in options {
            let Some(text) = opt.get("text").and_then(Value::as_str) else {
                continue;
            };
            let score = opt.get("_score").and_then(Value::as_f64).unwrap_or(0.0);
            let id = opt
                .get("_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            results.push(SuggestOption {
                text: text.to_owned(),
                score,
                id,
            });
        }
    }

    results
}

fn validate_index_name(index: &str) -> Result<(), SearchError> {
    if index.trim().is_empty() {
        return Err(SearchError::InvalidRequest(
            "index name must not be empty".to_owned(),
        ));
    }
    Ok(())
}

fn validate_doc_id(id: &str) -> Result<(), SearchError> {
    if id.trim().is_empty() {
        return Err(SearchError::InvalidRequest(
            "document id must not be empty".to_owned(),
        ));
    }
    Ok(())
}
