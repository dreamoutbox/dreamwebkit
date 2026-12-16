#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use dreamwebkit_cron::{CronConfig, CronError, CronJobService, OverlapPolicy};
use tokio::sync::Notify;
use tokio::task;
use tokio::time;

#[tokio::test(start_paused = true)]
async fn fires_on_six_field_schedule_and_stops_on_cancel() {
    let service = CronJobService::new(CronConfig::default());
    let runs = Arc::new(AtomicUsize::new(0));
    let runs_clone = Arc::clone(&runs);

    let handle = service
        .register("*/5 * * * * *", move || {
            let runs = Arc::clone(&runs_clone);
            async move {
                runs.fetch_add(1, Ordering::SeqCst);
            }
        })
        .expect("register 6-field job");

    task::yield_now().await;
    assert_eq!(runs.load(Ordering::SeqCst), 0);

    time::advance(Duration::from_secs(5)).await;
    task::yield_now().await;
    assert_eq!(runs.load(Ordering::SeqCst), 1);

    time::advance(Duration::from_secs(5)).await;
    task::yield_now().await;
    assert_eq!(runs.load(Ordering::SeqCst), 2);

    handle.cancel();
    assert!(handle.is_cancelled());
    task::yield_now().await;

    time::advance(Duration::from_secs(10)).await;
    task::yield_now().await;
    assert_eq!(runs.load(Ordering::SeqCst), 2);

    service.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn rejects_invalid_cron_expressions() {
    let service = CronJobService::new(CronConfig::default());

    let bad = service
        .register("not a cron", || async {})
        .expect_err("invalid expression must error");
    assert!(matches!(bad, CronError::InvalidExpression { .. }));

    let five_field = service
        .register("* * * * *", || async {})
        .expect_err("5-field expression must error");
    assert!(matches!(five_field, CronError::InvalidExpression { .. }));

    service.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn skip_overlap_policy_skips_ticks_while_running() {
    let service = CronJobService::new(CronConfig::default());
    let started = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(Notify::new());

    let started_clone = Arc::clone(&started);
    let finished_clone = Arc::clone(&finished);
    let release_clone = Arc::clone(&release);

    let _handle = service
        .register("*/2 * * * * *", move || {
            let started = Arc::clone(&started_clone);
            let finished = Arc::clone(&finished_clone);
            let release = Arc::clone(&release_clone);
            async move {
                started.fetch_add(1, Ordering::SeqCst);
                release.notified().await;
                finished.fetch_add(1, Ordering::SeqCst);
            }
        })
        .expect("register skip-overlap job");

    task::yield_now().await;

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert_eq!(finished.load(Ordering::SeqCst), 0);

    // Subsequent ticks while the first run is blocked must be skipped.
    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(started.load(Ordering::SeqCst), 1);

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(started.load(Ordering::SeqCst), 1);

    release.notify_one();
    task::yield_now().await;
    assert_eq!(finished.load(Ordering::SeqCst), 1);

    // Next tick after completion should run normally.
    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(started.load(Ordering::SeqCst), 2);

    release.notify_one();
    service.shutdown().await;
    assert_eq!(finished.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn allow_overlap_policy_runs_concurrently() {
    let config = CronConfig::new().with_overlap_policy(OverlapPolicy::Allow);
    let service = CronJobService::new(config);
    let started = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(Notify::new());

    let started_clone = Arc::clone(&started);
    let finished_clone = Arc::clone(&finished);
    let release_clone = Arc::clone(&release);

    let _handle = service
        .register("*/2 * * * * *", move || {
            let started = Arc::clone(&started_clone);
            let finished = Arc::clone(&finished_clone);
            let release = Arc::clone(&release_clone);
            async move {
                started.fetch_add(1, Ordering::SeqCst);
                release.notified().await;
                finished.fetch_add(1, Ordering::SeqCst);
            }
        })
        .expect("register allow-overlap job");

    task::yield_now().await;

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert_eq!(finished.load(Ordering::SeqCst), 0);

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(started.load(Ordering::SeqCst), 2);
    assert_eq!(finished.load(Ordering::SeqCst), 0);

    release.notify_waiters();
    service.shutdown().await;
    assert_eq!(finished.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn isolates_panics_and_continues_firing() {
    let service = CronJobService::new(CronConfig::default());
    let attempts = Arc::new(AtomicUsize::new(0));
    let succeeded = Arc::new(AtomicUsize::new(0));

    let attempts_clone = Arc::clone(&attempts);
    let succeeded_clone = Arc::clone(&succeeded);

    let _handle = service
        .register("*/2 * * * * *", move || {
            let attempts = Arc::clone(&attempts_clone);
            let succeeded = Arc::clone(&succeeded_clone);
            async move {
                let run_index = attempts.fetch_add(1, Ordering::SeqCst);
                if run_index == 0 {
                    panic!("simulated cron task panic");
                }
                succeeded.fetch_add(1, Ordering::SeqCst);
            }
        })
        .expect("register panicking job");

    task::yield_now().await;

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    assert_eq!(succeeded.load(Ordering::SeqCst), 0);

    // Second tick must still execute and overlap guard must have cleared on panic.
    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(succeeded.load(Ordering::SeqCst), 1);

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
    assert_eq!(succeeded.load(Ordering::SeqCst), 2);

    service.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn shutdown_drains_inflight_runs_and_rejects_new_registrations() {
    let service = Arc::new(CronJobService::new(CronConfig::default()));
    let started = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let release = Arc::new(Notify::new());

    let started_clone = Arc::clone(&started);
    let finished_clone = Arc::clone(&finished);
    let release_clone = Arc::clone(&release);

    let handle = service
        .register("*/2 * * * * *", move || {
            let started = Arc::clone(&started_clone);
            let finished = Arc::clone(&finished_clone);
            let release = Arc::clone(&release_clone);
            async move {
                started.store(true, Ordering::SeqCst);
                release.notified().await;
                finished.store(true, Ordering::SeqCst);
            }
        })
        .expect("register draining job");

    task::yield_now().await;
    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert!(started.load(Ordering::SeqCst));
    assert!(!finished.load(Ordering::SeqCst));

    let shutdown_done = Arc::new(AtomicBool::new(false));
    let shutdown_done_clone = Arc::clone(&shutdown_done);
    let service_clone = Arc::clone(&service);
    let shutdown_task = tokio::spawn(async move {
        service_clone.shutdown().await;
        shutdown_done_clone.store(true, Ordering::SeqCst);
    });

    task::yield_now().await;
    assert!(!shutdown_done.load(Ordering::SeqCst));
    assert!(handle.is_cancelled());

    release.notify_one();
    shutdown_task.await.expect("shutdown task completes");
    assert!(finished.load(Ordering::SeqCst));
    assert!(shutdown_done.load(Ordering::SeqCst));

    let post_shutdown = service.register("* * * * * *", || async {});
    assert!(matches!(post_shutdown, Err(CronError::Shutdown)));
}

#[tokio::test(start_paused = true)]
async fn register_sync_runs_and_isolates_panic() {
    let service = CronJobService::new(CronConfig::default());
    let attempts = Arc::new(AtomicUsize::new(0));
    let succeeded = Arc::new(AtomicUsize::new(0));

    let attempts_clone = Arc::clone(&attempts);
    let succeeded_clone = Arc::clone(&succeeded);

    let _handle = service
        .register_sync("*/2 * * * * *", move || {
            let run_index = attempts_clone.fetch_add(1, Ordering::SeqCst);
            if run_index == 0 {
                panic!("simulated sync job panic");
            }
            succeeded_clone.fetch_add(1, Ordering::SeqCst);
        })
        .expect("register sync job");

    task::yield_now().await;

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    assert_eq!(succeeded.load(Ordering::SeqCst), 0);

    time::advance(Duration::from_secs(2)).await;
    task::yield_now().await;
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(succeeded.load(Ordering::SeqCst), 1);

    service.shutdown().await;
}
