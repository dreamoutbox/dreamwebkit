#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use dreamwebkit_cron::{
    CronConfig, CronError, cronjob_init, cronjob_register, cronjob_register_sync, cronjob_shutdown,
};
use tokio::task;
use tokio::time;

static ASYNC_FN_RUNS: AtomicUsize = AtomicUsize::new(0);

async fn named_async_job() {
    ASYNC_FN_RUNS.fetch_add(1, Ordering::SeqCst);
}

#[tokio::test(start_paused = true)]
async fn global_init_register_and_shutdown_lifecycle() {
    cronjob_init(CronConfig::default()).expect("first global init succeeds");

    let second_init = cronjob_init(CronConfig::default());
    assert!(matches!(second_init, Err(CronError::AlreadyInitialized)));

    let closure_runs = Arc::new(AtomicUsize::new(0));
    let closure_runs_clone = Arc::clone(&closure_runs);
    let closure_handle = cronjob_register("*/3 * * * * *", move || {
        let closure_runs = Arc::clone(&closure_runs_clone);
        async move {
            closure_runs.fetch_add(1, Ordering::SeqCst);
        }
    })
    .expect("register async closure globally");

    let fn_handle = cronjob_register("*/3 * * * * *", named_async_job)
        .expect("register async fn item globally");

    let sync_runs = Arc::new(AtomicUsize::new(0));
    let sync_runs_clone = Arc::clone(&sync_runs);
    let sync_handle = cronjob_register_sync("*/3 * * * * *", move || {
        sync_runs_clone.fetch_add(1, Ordering::SeqCst);
    })
    .expect("register sync closure globally");

    task::yield_now().await;

    time::advance(Duration::from_secs(3)).await;
    task::yield_now().await;
    assert_eq!(closure_runs.load(Ordering::SeqCst), 1);
    assert_eq!(ASYNC_FN_RUNS.load(Ordering::SeqCst), 1);
    assert_eq!(sync_runs.load(Ordering::SeqCst), 1);

    closure_handle.cancel();
    fn_handle.cancel();
    sync_handle.cancel();

    cronjob_shutdown().await;

    let post_shutdown = cronjob_register("* * * * * *", || async {});
    assert!(matches!(post_shutdown, Err(CronError::Shutdown)));
}
