# cron

Demonstrates both the global `cronjob_register` convenience API and an app-owned `CronJobService` running 6-field (seconds-first) UTC cron jobs, with graceful shutdown on Ctrl-C.

## Run
```sh
cargo run --example cron --features cron
```
