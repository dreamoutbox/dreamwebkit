/// Summary of a zero-downtime alias-swapped reindex run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReindexReport {
    /// Name of the newly created backing index.
    pub target_index: String,
    /// Alias atomically pointed to `target_index`.
    pub alias: String,
    /// Total number of documents indexed across all batches.
    pub total_indexed: usize,
    /// Total number of documents that failed to index.
    pub total_failed: usize,
    /// Number of batches processed.
    pub batches: usize,
}
