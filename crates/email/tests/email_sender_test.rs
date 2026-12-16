#![allow(clippy::expect_used, clippy::unwrap_used)]

use dreamwebkit_email::{EmailMessage, EmailSender, MockEmailSender};

#[tokio::test]
async fn mock_sender_records_and_clears_messages() {
    let sender = MockEmailSender::new();
    let cloned = sender.clone();

    assert!(sender.last_message().expect("read empty").is_none());

    let msg = EmailMessage::new("user@example.com", "Welcome", "Hello world")
        .with_html_body("<p>Hello world</p>");
    sender.send(msg.clone()).await.expect("send message");

    let recorded = cloned.sent_messages().expect("read sent messages");
    assert_eq!(recorded, vec![msg.clone()]);
    assert_eq!(cloned.last_message().expect("read last"), Some(msg));

    sender.clear().expect("clear messages");
    assert!(cloned.sent_messages().expect("read cleared").is_empty());
}

#[cfg(feature = "smtp")]
#[tokio::test]
async fn smtp_config_redacts_password_and_validates_sender_address() {
    use dreamwebkit_email::{EmailError, SmtpConfig, SmtpEmailSender, SmtpTlsMode};

    let cfg = SmtpConfig::new("localhost", 1025, "no-reply@example.com")
        .with_credentials("smtp-user", "super-secret-pass")
        .with_tls(SmtpTlsMode::None);
    let debug_output = format!("{cfg:?}");
    assert!(!debug_output.contains("super-secret-pass"));
    assert!(debug_output.contains("[REDACTED]"));

    let valid_sender = SmtpEmailSender::new(&cfg).expect("valid smtp sender");
    let send_err = valid_sender
        .send(EmailMessage::new("not an email", "Test", "Body"))
        .await
        .expect_err("invalid recipient address must fail");
    assert!(matches!(send_err, EmailError::InvalidAddress(_)));

    let bad_from = SmtpConfig::new("localhost", 1025, "invalid-from").with_tls(SmtpTlsMode::None);
    let config_err = SmtpEmailSender::new(&bad_from)
        .err()
        .expect("invalid from address must fail");
    assert!(matches!(config_err, EmailError::InvalidAddress(_)));
}
