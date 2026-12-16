/// Transport security mode for [`crate::SmtpEmailSender`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SmtpTlsMode {
    /// No TLS encryption (suitable only for local dev servers such as Mailpit).
    None,
    /// Upgrade connection via STARTTLS (typically port 587).
    #[default]
    StartTls,
    /// Implicit TLS from connection start (typically port 465).
    ImplicitTls,
}
