use std::collections::BTreeMap;

use serde_json::Value;

/// A single typed document hit returned by [`crate::SearchService::search`].
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit<T> {
    /// Document identifier (`_id`).
    pub id: String,
    /// Index containing this document (`_index`).
    pub index: String,
    /// Relevance score (`_score`), or `None` when sorted without scoring.
    pub score: Option<f64>,
    /// Deserialized document source (`_source`).
    pub source: T,
    /// Highlighted field snippets, keyed by field name.
    pub highlights: BTreeMap<String, Vec<String>>,
    /// Sort cursor values returned by Elasticsearch (usable as `search_after` for next page).
    pub sort: Vec<Value>,
}
