/// Summary of migrations applied to a single module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    /// Module name whose migrations were checked or applied.
    pub module: String,
    /// Versions applied during this run, in execution order.
    pub applied: Vec<i64>,
}

impl MigrationReport {
    /// Number of migrations applied during this run.
    #[must_use]
    pub fn applied_count(&self) -> usize {
        self.applied.len()
    }

    /// Returns `true` when no pending migrations needed to be applied.
    #[must_use]
    pub fn is_up_to_date(&self) -> bool {
        self.applied.is_empty()
    }
}
