/// Single key/count bucket returned by a terms aggregation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregationBucket {
    /// Bucket key serialized as a string.
    pub key: String,
    /// Number of matching documents in this bucket.
    pub doc_count: u64,
}
