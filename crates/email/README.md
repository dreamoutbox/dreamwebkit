# dreamwebkit-email

Pluggable outbound email sender interface (`EmailSender` + `EmailMessage`) with an in-memory `MockEmailSender` for tests and an optional `SmtpEmailSender` powered by `lettre` (behind the `smtp` feature).
