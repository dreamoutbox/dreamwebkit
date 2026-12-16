//! Embedded PostgreSQL migration runner with per-module tracking tables.

mod error;
mod migration;
mod migration_report;
mod migration_runner;

pub use error::MigrateError;
pub use migration::Migration;
pub use migration_report::MigrationReport;
pub use migration_runner::MigrationRunner;
