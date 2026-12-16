use std::future::Future;
use std::sync::OnceLock;

use crate::{CronConfig, CronError, CronJobHandle, CronJobService};

static GLOBAL_CRON: OnceLock<CronJobService> = OnceLock::new();

fn global_service() -> &'static CronJobService {
    GLOBAL_CRON.get_or_init(CronJobService::default)
}

/// Explicitly initializes the process-wide global cron service with custom
/// configuration before the first call to [`cronjob_register`].
///
/// Returns [`CronError::AlreadyInitialized`] if the global service has already
/// been initialized.
pub fn cronjob_init(config: CronConfig) -> Result<(), CronError> {
    GLOBAL_CRON
        .set(CronJobService::new(config))
        .map_err(|_| CronError::AlreadyInitialized)
}

/// Registers an asynchronous job on the process-wide global cron service using
/// a 6-field (seconds-first) UTC cron expression such as `"0 10 * * * *"`.
///
/// Lazily initializes the global service with [`CronConfig::default`] if
/// [`cronjob_init`] has not been called.
pub fn cronjob_register<F, Fut>(expr: &str, job: F) -> Result<CronJobHandle, CronError>
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    global_service().register(expr, job)
}

/// Registers a synchronous job on the process-wide global cron service using
/// a 6-field (seconds-first) UTC cron expression.
///
/// Lazily initializes the global service with [`CronConfig::default`] if
/// [`cronjob_init`] has not been called.
pub fn cronjob_register_sync<F>(expr: &str, job: F) -> Result<CronJobHandle, CronError>
where
    F: Fn() + Send + Sync + 'static,
{
    global_service().register_sync(expr, job)
}

/// Shuts down the process-wide global cron service if it has been initialized,
/// stopping future ticks and awaiting in-flight job invocations.
pub async fn cronjob_shutdown() {
    if let Some(service) = GLOBAL_CRON.get() {
        service.shutdown().await;
    }
}
