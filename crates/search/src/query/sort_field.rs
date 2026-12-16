use serde_json::{Value, json};

use crate::SortOrder;

/// Single field sort clause for [`crate::SearchRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortField {
    /// Field name (or `"_score"`).
    pub field: String,
    /// Sort direction.
    pub order: SortOrder,
}

impl SortField {
    /// Creates a [`SortField`] sorting `field` in ascending order.
    #[must_use]
    pub fn asc(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            order: SortOrder::Asc,
        }
    }

    /// Creates a [`SortField`] sorting `field` in descending order.
    #[must_use]
    pub fn desc(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            order: SortOrder::Desc,
        }
    }

    pub(crate) fn to_es_json(&self) -> Value {
        json!({
            self.field.as_str(): {
                "order": self.order.as_str()
            }
        })
    }
}
