//! User management, authentication, sessions, JWT, and password reset.

pub mod credential;
mod error;
mod migrations;
mod model;
mod repository;
mod service;

pub use error::UserError;
pub use migrations::{migrate, pending_migrations};
pub use model::{NewUser, User};
pub use repository::{InMemoryUserRepository, PgUserRepository, UserRepository};
pub use service::{LoginIdentifier, UserService};
