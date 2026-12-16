use async_trait::async_trait;
use lettre::message::{Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::EmailMessage;
use crate::EmailSender;
use crate::SmtpConfig;
use crate::SmtpTlsMode;
use crate::UserError;

/// SMTP-backed [`EmailSender`] built on `lettre` (enabled via the `smtp` feature).
#[derive(Clone)]
pub struct SmtpEmailSender {
    from: Mailbox,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpEmailSender {
    /// Builds an [`SmtpEmailSender`] from `config`.
    pub fn new(config: &SmtpConfig) -> Result<Self, UserError> {
        let from: Mailbox = config
            .from
            .parse()
            .map_err(|err| UserError::EmailDelivery(format!("invalid 'from' address: {err}")))?;

        let mut builder = match config.tls {
            SmtpTlsMode::None => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
            }
            SmtpTlsMode::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(
                &config.host,
            )
            .map_err(|err| UserError::EmailDelivery(format!("smtp relay config error: {err}")))?,
            SmtpTlsMode::ImplicitTls => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host)
                .map_err(|err| {
                UserError::EmailDelivery(format!("smtp relay config error: {err}"))
            })?,
        };

        builder = builder.port(config.port);

        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            // Cloning credentials to pass owned Strings into lettre's Credentials::new.
            let creds = Credentials::new(username.clone(), password.clone());
            builder = builder.credentials(creds);
        }

        Ok(Self {
            from,
            transport: builder.build(),
        })
    }
}

#[async_trait]
impl EmailSender for SmtpEmailSender {
    async fn send(&self, message: EmailMessage) -> Result<(), UserError> {
        let to: Mailbox = message
            .to
            .parse()
            .map_err(|err| UserError::EmailDelivery(format!("invalid 'to' address: {err}")))?;

        let builder = Message::builder()
            // Cloning cached Mailbox for each outbound email envelope.
            .from(self.from.clone())
            .to(to)
            .subject(message.subject);

        let email = match message.html_body {
            Some(html) => builder.multipart(
                MultiPart::alternative()
                    .singlepart(SinglePart::plain(message.text_body))
                    .singlepart(SinglePart::html(html)),
            ),
            None => builder.body(message.text_body),
        }
        .map_err(|err| UserError::EmailDelivery(format!("failed to build email: {err}")))?;

        self.transport
            .send(email)
            .await
            .map_err(|err| UserError::EmailDelivery(format!("smtp send failed: {err}")))?;

        Ok(())
    }
}
