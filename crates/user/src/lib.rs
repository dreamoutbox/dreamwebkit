//! User management, authentication, sessions, JWT, and password reset.

#[cfg(feature = "axum")]
pub mod axum;
pub mod credential;
mod email;
mod error;
mod jwt;
mod migrations;
mod model;
mod password_reset;
mod repository;
mod service;
mod session;

pub use email::{EmailMessage, EmailSender, MockEmailSender};
#[cfg(feature = "smtp")]
pub use email::{SmtpConfig, SmtpEmailSender, SmtpTlsMode};
pub use error::UserError;
pub use jwt::{JwtClaims, JwtConfig, JwtService, sign_jwt, verify_jwt};
pub use migrations::{migrate, pending_migrations};
pub use model::{NewUser, User};
pub use password_reset::{
    InMemoryPasswordResetRepository, PasswordResetConfig, PasswordResetRepository,
    PasswordResetService, PasswordResetToken, PgPasswordResetRepository,
};
pub use repository::{InMemoryUserRepository, PgUserRepository, UserRepository};
pub use service::{LoginIdentifier, UserService};
pub use session::{
    CookieConfig, CreatedSession, InMemorySessionRepository, PgSessionRepository, SameSite,
    Session, SessionRepository, SessionService,
};
