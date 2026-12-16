use serde_json::{Map, Value, json};

use crate::{SearchFilter, SortField, TermsAggregation};

/// Parameters for a full-text and/or filtered Elasticsearch search query.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchRequest {
    /// Optional full-text search query string. If `None` or blank, matches all documents.
    pub text: Option<String>,
    /// Fields searched by `multi_match` when `text` is set; if empty, uses `simple_query_string`.
    pub fields: Vec<String>,
    /// Filter clauses applied in filter context (non-scoring, cacheable).
    pub filters: Vec<SearchFilter>,
    /// Pagination offset (`from`). Avoid combining with `search_after`.
    pub from: Option<u64>,
    /// Maximum hits returned (`size`).
    pub size: Option<u64>,
    /// Ordered list of sort clauses (required when using `search_after` cursor pagination).
    pub sort: Vec<SortField>,
    /// Cursor values taken from the previous page's [`crate::SearchResponse::next_search_after`].
    pub search_after: Vec<Value>,
    /// Fields for which Elasticsearch should return highlight snippets.
    pub highlight_fields: Vec<String>,
    /// Optional named `terms` bucket aggregations computed alongside search hits.
    pub terms_aggs: Vec<TermsAggregation>,
}

impl SearchRequest {
    /// Creates a [`SearchRequest`] with a full-text query string.
    #[must_use]
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::default()
        }
    }

    pub(crate) fn to_es_body(&self) -> Value {
        let must_clause = match self.text.as_deref().map(str::trim) {
            Some(query) if !query.is_empty() => {
                if self.fields.is_empty() {
                    json!({ "simple_query_string": { "query": query } })
                } else {
                    json!({
                        "multi_match": {
                            "query": query,
                            "fields": self.fields
                        }
                    })
                }
            }
            _ => json!({ "match_all": {} }),
        };

        let query = if self.filters.is_empty() {
            must_clause
        } else {
            let filter_clauses: Vec<Value> =
                self.filters.iter().map(SearchFilter::to_es_json).collect();
            json!({
                "bool": {
                    "must": [must_clause],
                    "filter": filter_clauses
                }
            })
        };

        let mut body = Map::new();
        body.insert("query".to_owned(), query);

        if let Some(from) = self.from {
            body.insert("from".to_owned(), json!(from));
        }
        if let Some(size) = self.size {
            body.insert("size".to_owned(), json!(size));
        }
        if !self.sort.is_empty() {
            let sort_clauses: Vec<Value> = self.sort.iter().map(SortField::to_es_json).collect();
            body.insert("sort".to_owned(), Value::Array(sort_clauses));
        }
        if !self.search_after.is_empty() {
            // Cloning cursor JSON values to construct the request body.
            body.insert(
                "search_after".to_owned(),
                Value::Array(self.search_after.clone()),
            );
        }
        if !self.highlight_fields.is_empty() {
            let mut fields_map = Map::new();
            for field in &self.highlight_fields {
                fields_map.insert(field.clone(), json!({}));
            }
            body.insert(
                "highlight".to_owned(),
                json!({ "fields": Value::Object(fields_map) }),
            );
        }
        if !self.terms_aggs.is_empty() {
            let mut aggs_map = Map::new();
            for agg in &self.terms_aggs {
                aggs_map.insert(agg.name.clone(), agg.to_es_json());
            }
            body.insert("aggs".to_owned(), Value::Object(aggs_map));
        }

        Value::Object(body)
    }
}
