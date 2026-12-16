use serde_json::{Value, json};

/// Autocomplete/completion suggester request for [`crate::SearchService::suggest`].
///
/// Requires the target `field` to be mapped as `"type": "completion"` in Elasticsearch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestRequest {
    /// Completion-mapped field name.
    pub field: String,
    /// User-typed prefix to complete.
    pub prefix: String,
    /// Maximum suggestions returned (default: 5).
    pub size: u32,
    /// Enables edit-distance fuzziness (`"fuzziness": "AUTO"`).
    pub fuzzy: bool,
}

impl SuggestRequest {
    /// Creates a [`SuggestRequest`] completing `prefix` against `field`.
    #[must_use]
    pub fn new(field: impl Into<String>, prefix: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            prefix: prefix.into(),
            size: 5,
            fuzzy: false,
        }
    }

    /// Sets the maximum number of suggestions returned.
    #[must_use]
    pub const fn with_size(mut self, size: u32) -> Self {
        self.size = size;
        self
    }

    /// Enables or disables automatic typo-tolerant fuzziness.
    #[must_use]
    pub const fn with_fuzzy(mut self, fuzzy: bool) -> Self {
        self.fuzzy = fuzzy;
        self
    }

    pub(crate) fn to_es_body(&self) -> Value {
        let mut completion = json!({
            "field": self.field,
            "size": self.size,
            "skip_duplicates": true
        });
        if self.fuzzy
            && let Some(obj) = completion.as_object_mut()
        {
            obj.insert("fuzzy".to_owned(), json!({ "fuzziness": "AUTO" }));
        }

        json!({
            "_source": false,
            "suggest": {
                "autocomplete": {
                    "prefix": self.prefix,
                    "completion": completion
                }
            }
        })
    }
}
