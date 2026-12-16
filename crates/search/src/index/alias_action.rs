use serde_json::{Value, json};

/// Atomic alias mutation action sent to Elasticsearch's `_aliases` endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasAction {
    /// Attaches `alias` to `index`.
    Add {
        /// Backing index name.
        index: String,
        /// Alias name.
        alias: String,
    },
    /// Detaches `alias` from `index`.
    Remove {
        /// Backing index name.
        index: String,
        /// Alias name.
        alias: String,
    },
}

impl AliasAction {
    /// Creates an [`AliasAction::Add`] action.
    #[must_use]
    pub fn add(index: impl Into<String>, alias: impl Into<String>) -> Self {
        Self::Add {
            index: index.into(),
            alias: alias.into(),
        }
    }

    /// Creates an [`AliasAction::Remove`] action.
    #[must_use]
    pub fn remove(index: impl Into<String>, alias: impl Into<String>) -> Self {
        Self::Remove {
            index: index.into(),
            alias: alias.into(),
        }
    }

    pub(crate) fn to_es_json(&self) -> Value {
        match self {
            Self::Add { index, alias } => json!({
                "add": { "index": index, "alias": alias }
            }),
            Self::Remove { index, alias } => json!({
                "remove": { "index": index, "alias": alias }
            }),
        }
    }
}
