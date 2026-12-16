use thiserror::Error;

/// Errors produced by [`crate::EmailSender`] implementations and SMTP configuration.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EmailError {
    /// Sender or recipient address could not be parsed.
    #[error("invalid email address: {0}")]
    InvalidAddress(String),

    /// Email transport configuration is invalid.
    #[error("email configuration error: {0}")]
    Config(String),

    /// Building or delivering the email message failed.
    #[error("email delivery failed: {0}")]
    Delivery(String),

    /// Unexpected internal error (for example a poisoned lock).
    #[error("internal error: {0}")]
    Internal(String),
}
