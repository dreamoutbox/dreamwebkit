//! Cookie-backed user session persistence and validation.

mod cookie_config;
mod created_session;
mod in_memory_session_repository;
mod pg_session_repository;
mod same_site;
#[allow(clippy::module_inception)]
mod session;
mod session_service;
mod traits;

pub use cookie_config::CookieConfig;
pub use created_session::CreatedSession;
pub use in_memory_session_repository::InMemorySessionRepository;
pub use pg_session_repository::PgSessionRepository;
pub use same_site::SameSite;
pub use session::Session;
pub use session_service::SessionService;
pub use traits::SessionRepository;
