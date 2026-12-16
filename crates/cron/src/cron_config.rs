use crate::OverlapPolicy;

/// Configuration options for [`crate::CronJobService`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CronConfig {
    /// Policy controlling overlapping executions of the same job.
    pub overlap_policy: OverlapPolicy,
}

impl CronConfig {
    /// Creates a new configuration with default settings ([`OverlapPolicy::Skip`]).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the overlap policy for registered jobs.
    #[must_use]
    pub fn with_overlap_policy(mut self, overlap_policy: OverlapPolicy) -> Self {
        self.overlap_policy = overlap_policy;
        self
    }
}
