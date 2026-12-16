use anyhow::Result;
use dreamwebkit::cron::{
    CronConfig, CronJobService, cronjob_init, cronjob_register, cronjob_shutdown,
};
use tokio::signal;
use tracing_subscriber::EnvFilter;

async fn hourly_cleanup() {
    tracing::info!("running hourly cleanup job (0 10 * * * *)");
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    // Global scheduler API: optional explicit init before registering jobs.
    cronjob_init(CronConfig::default())?;
    let _hourly_handle = cronjob_register("0 10 * * * *", hourly_cleanup)?;
    let _global_tick_handle = cronjob_register("*/2 * * * * *", || async {
        tracing::info!("global cron job tick (every 2s)");
    })?;

    // App-owned scheduler instance for explicit lifecycle management.
    let service = CronJobService::new(CronConfig::default());
    let _service_async_handle = service.register("*/3 * * * * *", || async {
        tracing::info!("service async cron job tick (every 3s)");
    })?;
    let _service_sync_handle = service.register_sync("*/5 * * * * *", || {
        tracing::info!("service sync cron job tick (every 5s)");
    })?;

    tracing::info!("cron jobs started; press Ctrl-C to shut down");
    signal::ctrl_c().await?;

    tracing::info!("shutting down cron schedulers");
    service.shutdown().await;
    cronjob_shutdown().await;
    tracing::info!("cron schedulers stopped cleanly");
    Ok(())
}
