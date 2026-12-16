use thiserror::Error;

/// Errors returned when configuring, registering, or managing cron jobs.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CronError {
    /// The supplied cron expression could not be parsed as a valid 6-field schedule.
    #[error("invalid cron expression `{expression}`: {reason}")]
    InvalidExpression {
        /// The raw cron expression string that failed validation.
        expression: String,
        /// Human-readable parse failure details.
        reason: String,
    },

    /// The global cron service was already initialized before `cronjob_init` was called.
    #[error("global cron service is already initialized")]
    AlreadyInitialized,

    /// The cron service has already been shut down and no longer accepts new jobs.
    #[error("cron service has been shut down")]
    Shutdown,
}
