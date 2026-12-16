use tokio::sync::watch;

/// Handle for a registered cron job, allowing individual cancellation.
#[derive(Debug, Clone)]
pub struct CronJobHandle {
    cancel_tx: watch::Sender<bool>,
}

impl CronJobHandle {
    pub(crate) fn new(cancel_tx: watch::Sender<bool>) -> Self {
        Self { cancel_tx }
    }

    /// Cancels future scheduled ticks for this job.
    ///
    /// Already-running invocations continue executing until completion or
    /// service shutdown.
    pub fn cancel(&self) {
        self.cancel_tx.send_if_modified(|cancelled| {
            if *cancelled {
                false
            } else {
                *cancelled = true;
                true
            }
        });
    }

    /// Returns `true` if this job has been cancelled or the service shut down.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        *self.cancel_tx.borrow()
    }
}
