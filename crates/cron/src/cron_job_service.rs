use std::future::Future;
use std::mem;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};
use cron::Schedule;
use tokio::sync::watch;
use tokio::task::{JoinError, JoinHandle, JoinSet};
use tokio::time;
use tokio::time::Instant;

use crate::{CronConfig, CronError, CronJobHandle, OverlapPolicy};

#[derive(Debug, Default)]
struct ServiceState {
    is_shutdown: bool,
    job_cancellers: Vec<watch::Sender<bool>>,
    scheduler_handles: Vec<JoinHandle<()>>,
}

struct RunningGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::Release);
    }
}

/// Manages scheduled 6-field UTC cron jobs with overlap protection, panic
/// isolation, and graceful shutdown.
#[derive(Debug)]
pub struct CronJobService {
    config: CronConfig,
    state: Mutex<ServiceState>,
    shutdown_tx: watch::Sender<bool>,
}

impl CronJobService {
    /// Creates a new [`CronJobService`] with the given configuration.
    #[must_use]
    pub fn new(config: CronConfig) -> Self {
        let (shutdown_tx, _) = watch::channel(false);
        Self {
            config,
            state: Mutex::new(ServiceState::default()),
            shutdown_tx,
        }
    }

    /// Registers an asynchronous cron job using a 6-field (seconds-first) UTC
    /// expression such as `"0 10 * * * *"`.
    ///
    /// Returns [`CronError::Shutdown`] if the service has already been shut down,
    /// or [`CronError::InvalidExpression`] if `expr` fails validation.
    pub fn register<F, Fut>(&self, expr: &str, job: F) -> Result<CronJobHandle, CronError>
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.ensure_active()?;
        let schedule = parse_schedule(expr)?;

        let base_wall = Utc::now();
        let base_instant = Instant::now();
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let shutdown_rx = self.shutdown_tx.subscribe();

        let job = Arc::new(job);
        let expr_owned = expr.to_owned();
        let overlap_policy = self.config.overlap_policy;

        let handle = tokio::spawn(run_job_loop(
            schedule,
            expr_owned,
            job,
            overlap_policy,
            base_wall,
            base_instant,
            cancel_rx,
            shutdown_rx,
        ));

        self.track_job(cancel_tx.clone(), handle)?;
        Ok(CronJobHandle::new(cancel_tx))
    }

    /// Registers a synchronous cron job using a 6-field (seconds-first) UTC
    /// expression.
    ///
    /// Returns [`CronError::Shutdown`] if the service has already been shut down,
    /// or [`CronError::InvalidExpression`] if `expr` fails validation.
    pub fn register_sync<F>(&self, expr: &str, job: F) -> Result<CronJobHandle, CronError>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let job = Arc::new(job);
        self.register(expr, move || {
            // Arc clone keeps the closure Fn while running synchronously inside the spawned task.
            let job = Arc::clone(&job);
            async move {
                job();
            }
        })
    }

    /// Stops all scheduled job loops from firing future ticks and awaits all
    /// in-flight job invocations until they complete.
    pub async fn shutdown(&self) {
        let (handles, cancellers) = {
            let Ok(mut state) = self.state.lock() else {
                tracing::error!("cron service state mutex poisoned during shutdown");
                return;
            };
            state.is_shutdown = true;
            let handles = mem::take(&mut state.scheduler_handles);
            let cancellers = mem::take(&mut state.job_cancellers);
            (handles, cancellers)
        };

        mark_watch_true(&self.shutdown_tx);
        for canceller in cancellers {
            mark_watch_true(&canceller);
        }

        for handle in handles {
            if let Err(err) = handle.await
                && err.is_panic()
            {
                tracing::error!(error = %err, "cron scheduler task panicked during shutdown");
            }
        }
    }

    fn ensure_active(&self) -> Result<(), CronError> {
        let Ok(state) = self.state.lock() else {
            return Err(CronError::Shutdown);
        };
        if state.is_shutdown {
            return Err(CronError::Shutdown);
        }
        Ok(())
    }

    fn track_job(
        &self,
        cancel_tx: watch::Sender<bool>,
        handle: JoinHandle<()>,
    ) -> Result<(), CronError> {
        let Ok(mut state) = self.state.lock() else {
            mark_watch_true(&cancel_tx);
            handle.abort();
            return Err(CronError::Shutdown);
        };
        if state.is_shutdown {
            drop(state);
            mark_watch_true(&cancel_tx);
            handle.abort();
            return Err(CronError::Shutdown);
        }
        state.scheduler_handles.retain(|task| !task.is_finished());
        state.job_cancellers.retain(|tx| !tx.is_closed());
        state.job_cancellers.push(cancel_tx);
        state.scheduler_handles.push(handle);
        Ok(())
    }
}

impl Default for CronJobService {
    fn default() -> Self {
        Self::new(CronConfig::default())
    }
}

fn parse_schedule(expr: &str) -> Result<Schedule, CronError> {
    use std::str::FromStr;

    Schedule::from_str(expr).map_err(|err| CronError::InvalidExpression {
        expression: expr.to_owned(),
        reason: err.to_string(),
    })
}

fn mark_watch_true(tx: &watch::Sender<bool>) {
    tx.send_if_modified(|value| {
        if *value {
            false
        } else {
            *value = true;
            true
        }
    });
}

fn simulated_now(base_wall: DateTime<Utc>, base_instant: Instant) -> DateTime<Utc> {
    // Derive UTC time from tokio::time::Instant so tokio::time::pause() and advance() control ticks.
    let elapsed = Duration::from_std(base_instant.elapsed()).unwrap_or_default();
    base_wall + elapsed
}

fn log_join_result(join_result: Result<(), JoinError>, expr: &str) {
    if let Err(err) = join_result
        && err.is_panic()
    {
        tracing::error!(expression = %expr, error = %err, "scheduled cron job panicked");
    }
}

fn spawn_invocation<F, Fut>(
    active_runs: &mut JoinSet<()>,
    job: &Arc<F>,
    running: &Arc<AtomicBool>,
    overlap_policy: OverlapPolicy,
    expr: &str,
) where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let guard = match overlap_policy {
        OverlapPolicy::Skip => {
            if running
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                tracing::debug!(expression = %expr, "skipping overlapping cron job execution");
                return;
            }
            Some(RunningGuard {
                flag: Arc::clone(running),
            })
        }
        OverlapPolicy::Allow => None,
    };

    let job = Arc::clone(job);
    active_runs.spawn(async move {
        let _guard = guard;
        job().await;
    });
}

async fn wait_for_tick(
    target_instant: Instant,
    cancel_rx: &mut watch::Receiver<bool>,
    shutdown_rx: &mut watch::Receiver<bool>,
    active_runs: &mut JoinSet<()>,
    expr: &str,
) -> bool {
    let sleep = time::sleep_until(target_instant);
    tokio::pin!(sleep);

    loop {
        tokio::select! {
            biased;
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow_and_update() {
                    return false;
                }
            }
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow_and_update() {
                    return false;
                }
            }
            Some(join_result) = active_runs.join_next(), if !active_runs.is_empty() => {
                log_join_result(join_result, expr);
            }
            _ = &mut sleep => {
                return true;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_job_loop<F, Fut>(
    schedule: Schedule,
    expr: String,
    job: Arc<F>,
    overlap_policy: OverlapPolicy,
    base_wall: DateTime<Utc>,
    base_instant: Instant,
    mut cancel_rx: watch::Receiver<bool>,
    mut shutdown_rx: watch::Receiver<bool>,
) where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let running = Arc::new(AtomicBool::new(false));
    let mut active_runs = JoinSet::new();
    let mut cursor = simulated_now(base_wall, base_instant);

    loop {
        if *shutdown_rx.borrow_and_update() || *cancel_rx.borrow_and_update() {
            break;
        }

        let Some(next_tick) = schedule.after(&cursor).next() else {
            tracing::debug!(expression = %expr, "cron schedule has no upcoming occurrences");
            break;
        };

        let target_instant = (next_tick - base_wall)
            .to_std()
            .ok()
            .and_then(|offset| base_instant.checked_add(offset))
            .unwrap_or_else(Instant::now);

        let fired = wait_for_tick(
            target_instant,
            &mut cancel_rx,
            &mut shutdown_rx,
            &mut active_runs,
            &expr,
        )
        .await;

        if !fired {
            break;
        }

        spawn_invocation(&mut active_runs, &job, &running, overlap_policy, &expr);
        cursor = simulated_now(base_wall, base_instant).max(next_tick);
    }

    while let Some(join_result) = active_runs.join_next().await {
        log_join_result(join_result, &expr);
    }
}
