//! Pluggable outbound email delivery abstraction with mock and SMTP implementations.

mod email_message;
mod error;
mod mock_email_sender;
#[cfg(feature = "smtp")]
mod smtp_config;
#[cfg(feature = "smtp")]
mod smtp_email_sender;
#[cfg(feature = "smtp")]
mod smtp_tls_mode;
mod traits;

pub use email_message::EmailMessage;
pub use error::EmailError;
pub use mock_email_sender::MockEmailSender;
#[cfg(feature = "smtp")]
pub use smtp_config::SmtpConfig;
#[cfg(feature = "smtp")]
pub use smtp_email_sender::SmtpEmailSender;
#[cfg(feature = "smtp")]
pub use smtp_tls_mode::SmtpTlsMode;
pub use traits::EmailSender;
