//! User management, authentication, sessions, JWT, and password reset.

pub mod credential;
mod error;
mod migrations;
mod model;
mod repository;

pub use error::UserError;
pub use migrations::{migrate, pending_migrations};
pub use model::{NewUser, User};
pub use repository::{InMemoryUserRepository, UserRepository};
