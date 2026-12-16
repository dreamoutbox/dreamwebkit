# dreamwebkit-cron

Tokio-based 6-field (seconds-first) UTC cron job scheduler supporting both an app-owned `CronJobService` and a process-wide `cronjob_register` API with overlap protection, task-boundary panic isolation, and graceful shutdown.
