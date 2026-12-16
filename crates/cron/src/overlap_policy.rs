/// Controls how the scheduler behaves when a cron tick fires while the previous
/// execution of the same job is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlapPolicy {
    /// Skip the new tick if the previous run is still in progress.
    #[default]
    Skip,
    /// Spawn the new run concurrently even if a previous run is still active.
    Allow,
}
