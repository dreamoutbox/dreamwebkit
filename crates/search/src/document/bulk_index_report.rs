/// Summary returned by [`crate::SearchService::bulk_index`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BulkIndexReport {
    /// Count of documents indexed successfully.
    pub indexed: usize,
    /// Count of documents that failed to index.
    pub failed: usize,
    /// Diagnostic messages for failed items.
    pub errors: Vec<String>,
}

impl BulkIndexReport {
    /// Returns `true` when at least one bulk item failed.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.failed > 0 || !self.errors.is_empty()
    }
}
