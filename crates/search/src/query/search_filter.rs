use serde_json::{Map, Value, json};

/// Filter clause combined into the `bool.filter` array of a [`crate::SearchRequest`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum SearchFilter {
    /// Exact single-value match (`term`).
    Term {
        /// Target keyword/numeric/boolean field.
        field: String,
        /// Exact value to match.
        value: Value,
    },
    /// Match any of several exact values (`terms`).
    Terms {
        /// Target keyword/numeric field.
        field: String,
        /// Accepted values.
        values: Vec<Value>,
    },
    /// Numeric or date range constraint (`range`).
    Range {
        /// Target field.
        field: String,
        /// Inclusive lower bound (`>=`).
        gte: Option<Value>,
        /// Exclusive lower bound (`>`).
        gt: Option<Value>,
        /// Inclusive upper bound (`<=`).
        lte: Option<Value>,
        /// Exclusive upper bound (`<`).
        lt: Option<Value>,
    },
    /// Matches documents where `field` has any non-null value (`exists`).
    Exists {
        /// Target field.
        field: String,
    },
    /// Escape hatch for arbitrary Elasticsearch Query DSL JSON filter clauses.
    Raw(Value),
}

impl SearchFilter {
    /// Builds an exact `term` filter clause.
    #[must_use]
    pub fn term(field: impl Into<String>, value: impl Into<Value>) -> Self {
        Self::Term {
            field: field.into(),
            value: value.into(),
        }
    }

    /// Builds a `terms` filter matching any of `values`.
    #[must_use]
    pub fn terms(field: impl Into<String>, values: Vec<Value>) -> Self {
        Self::Terms {
            field: field.into(),
            values,
        }
    }

    /// Builds an `exists` filter requiring `field` to be present.
    #[must_use]
    pub fn exists(field: impl Into<String>) -> Self {
        Self::Exists {
            field: field.into(),
        }
    }

    pub(crate) fn to_es_json(&self) -> Value {
        match self {
            Self::Term { field, value } => json!({ "term": { field: value } }),
            Self::Terms { field, values } => json!({ "terms": { field: values } }),
            Self::Range {
                field,
                gte,
                gt,
                lte,
                lt,
            } => {
                let mut bounds = Map::new();
                if let Some(val) = gte {
                    bounds.insert("gte".to_owned(), val.clone());
                }
                if let Some(val) = gt {
                    bounds.insert("gt".to_owned(), val.clone());
                }
                if let Some(val) = lte {
                    bounds.insert("lte".to_owned(), val.clone());
                }
                if let Some(val) = lt {
                    bounds.insert("lt".to_owned(), val.clone());
                }
                json!({ "range": { field: Value::Object(bounds) } })
            }
            Self::Exists { field } => json!({ "exists": { "field": field } }),
            Self::Raw(raw) => raw.clone(),
        }
    }
}
