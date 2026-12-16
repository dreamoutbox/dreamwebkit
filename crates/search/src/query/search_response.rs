use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{AggregationBucket, SearchError, SearchHit};

/// Typed search response returned by [`crate::SearchService::search`].
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResponse<T> {
    /// Total matching hit count reported by Elasticsearch.
    pub total: u64,
    /// Whether `total` is exact (`"eq"`) or a lower bound (`"gte"`).
    pub total_relation: String,
    /// Server-side execution time in milliseconds (`took`).
    pub took_ms: u64,
    /// Deserialized hits in returned order.
    pub hits: Vec<SearchHit<T>>,
    /// Parsed bucket aggregations keyed by the requested aggregation name.
    pub aggregations: BTreeMap<String, Vec<AggregationBucket>>,
}

impl<T> SearchResponse<T> {
    /// Returns the `search_after` cursor for fetching the next page, if the last hit has sort values.
    #[must_use]
    pub fn next_search_after(&self) -> Option<Vec<Value>> {
        let last = self.hits.last()?;
        if last.sort.is_empty() {
            None
        } else {
            // Cloning cursor values so the caller can feed them into the next SearchRequest.
            Some(last.sort.clone())
        }
    }
}

#[derive(Deserialize)]
struct RawSearchResponse {
    #[serde(default)]
    took: u64,
    hits: RawHitsEnvelope,
    #[serde(default)]
    aggregations: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct RawHitsEnvelope {
    #[serde(default)]
    total: Option<RawTotal>,
    #[serde(default)]
    hits: Vec<RawHit>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawTotal {
    Structured { value: u64, relation: String },
    Count(u64),
}

#[derive(Deserialize)]
struct RawHit {
    #[serde(rename = "_id")]
    id: String,
    #[serde(rename = "_index")]
    index: String,
    #[serde(rename = "_score")]
    score: Option<f64>,
    #[serde(rename = "_source")]
    source: Value,
    #[serde(default)]
    highlight: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    sort: Vec<Value>,
}

impl<T: DeserializeOwned> SearchResponse<T> {
    pub(crate) fn from_es_json(raw: Value) -> Result<Self, SearchError> {
        let parsed: RawSearchResponse = serde_json::from_value(raw)?;

        let (total, total_relation) = match parsed.hits.total {
            Some(RawTotal::Structured { value, relation }) => (value, relation),
            Some(RawTotal::Count(value)) => (value, "eq".to_owned()),
            None => (parsed.hits.hits.len() as u64, "eq".to_owned()),
        };

        let mut hits = Vec::with_capacity(parsed.hits.hits.len());
        for raw_hit in parsed.hits.hits {
            let source: T = serde_json::from_value(raw_hit.source)?;
            hits.push(SearchHit {
                id: raw_hit.id,
                index: raw_hit.index,
                score: raw_hit.score,
                source,
                highlights: raw_hit.highlight,
                sort: raw_hit.sort,
            });
        }

        let aggregations = parse_aggregations(&parsed.aggregations);

        Ok(Self {
            total,
            total_relation,
            took_ms: parsed.took,
            hits,
            aggregations,
        })
    }
}

fn parse_aggregations(raw: &BTreeMap<String, Value>) -> BTreeMap<String, Vec<AggregationBucket>> {
    let mut parsed = BTreeMap::new();
    for (name, body) in raw {
        let Some(raw_buckets) = body.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        let mut buckets = Vec::with_capacity(raw_buckets.len());
        for item in raw_buckets {
            let key = match item.get("key") {
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
                None => continue,
            };
            let doc_count = item.get("doc_count").and_then(Value::as_u64).unwrap_or(0);
            buckets.push(AggregationBucket { key, doc_count });
        }
        parsed.insert(name.clone(), buckets);
    }
    parsed
}
