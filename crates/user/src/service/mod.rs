//! High-level user registration, lookup, and authentication service.

mod login_identifier;
mod user_service;

pub use login_identifier::LoginIdentifier;
pub use user_service::UserService;
