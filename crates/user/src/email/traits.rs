use async_trait::async_trait;

use crate::EmailMessage;
use crate::UserError;

/// Pluggable outbound email sender interface.
///
/// Use [`crate::MockEmailSender`] in tests, [`crate::SmtpEmailSender`] (behind the `smtp`
/// feature) for SMTP relays, or implement this trait for transactional email APIs.
#[async_trait]
pub trait EmailSender: Send + Sync {
    /// Delivers a single [`EmailMessage`].
    async fn send(&self, message: EmailMessage) -> Result<(), UserError>;
}
