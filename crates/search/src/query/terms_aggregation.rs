use serde_json::{Value, json};

/// Terms bucket aggregation attached to a [`crate::SearchRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermsAggregation {
    /// Output aggregation key returned in [`crate::SearchResponse::aggregations`].
    pub name: String,
    /// Keyword or numeric field to group documents by.
    pub field: String,
    /// Optional maximum number of top buckets returned (Elasticsearch default: 10).
    pub size: Option<u32>,
}

impl TermsAggregation {
    /// Creates a [`TermsAggregation`] named `name` aggregating on `field`.
    #[must_use]
    pub fn new(name: impl Into<String>, field: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            field: field.into(),
            size: None,
        }
    }

    /// Limits the maximum number of returned buckets.
    #[must_use]
    pub const fn with_size(mut self, size: u32) -> Self {
        self.size = Some(size);
        self
    }

    pub(crate) fn to_es_json(&self) -> Value {
        match self.size {
            Some(size) => json!({ "terms": { "field": self.field, "size": size } }),
            None => json!({ "terms": { "field": self.field } }),
        }
    }
}
