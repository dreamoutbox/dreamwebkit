use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// Settings, mappings, and initial aliases for creating an Elasticsearch index.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndexDefinition {
    /// Optional index `settings` JSON object (number of shards, analyzers, etc.).
    pub settings: Option<Value>,
    /// Optional index `mappings` JSON object (`properties`, `dynamic`, etc.).
    pub mappings: Option<Value>,
    /// Optional aliases created atomically with the index.
    pub aliases: BTreeMap<String, Value>,
}

impl IndexDefinition {
    /// Creates an [`IndexDefinition`] with the given `mappings` JSON.
    #[must_use]
    pub fn with_mappings(mappings: Value) -> Self {
        Self {
            mappings: Some(mappings),
            ..Self::default()
        }
    }

    /// Attaches index `settings` JSON.
    #[must_use]
    pub fn with_settings(mut self, settings: Value) -> Self {
        self.settings = Some(settings);
        self
    }

    pub(crate) fn to_es_body(&self) -> Value {
        let mut map = Map::new();
        if let Some(settings) = &self.settings {
            map.insert("settings".to_owned(), settings.clone());
        }
        if let Some(mappings) = &self.mappings {
            map.insert("mappings".to_owned(), mappings.clone());
        }
        if !self.aliases.is_empty() {
            let mut aliases_obj = Map::new();
            for (name, cfg) in &self.aliases {
                aliases_obj.insert(name.clone(), cfg.clone());
            }
            map.insert("aliases".to_owned(), Value::Object(aliases_obj));
        }
        Value::Object(map)
    }
}
