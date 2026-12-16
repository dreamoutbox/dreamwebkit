# dreamwebkit-cron

Tokio-based 6-field (seconds-first) UTC cron job scheduler supporting both an app-owned `CronJobService` and a process-wide `cronjob_register` API with overlap protection, task-boundary panic isolation, and graceful shutdown.

## Features

- `CronJobService`: app-owned scheduler with `register`, `register_sync`, `shutdown`, and `CronJobHandle::cancel`.
- Global scheduler API: `cronjob_init`, `cronjob_register`, `cronjob_register_sync`, and `cronjob_shutdown`.
- `OverlapPolicy`: choose between `Skip` (default, skip next tick if previous run is still active) and `Allow` (concurrent execution).
- Task-boundary panic isolation so a panicking job does not crash the scheduler loop.

## Quick Example

```rust,no_run
use dreamwebkit_cron::{CronConfig, CronJobService};

# async fn run() -> Result<(), dreamwebkit_cron::CronError> {
let service = CronJobService::new(CronConfig::default());
let handle = service.register("*/5 * * * * *", || async {
    println!("cron tick");
})?;

handle.cancel();
service.shutdown().await;
# Ok(())
# }
```
