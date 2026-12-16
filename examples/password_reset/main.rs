use std::env;

use anyhow::{Context, Result};
use dreamwebkit::email::{MockEmailSender, SmtpConfig, SmtpEmailSender, SmtpTlsMode};
use dreamwebkit::user::{
    LoginIdentifier, PasswordResetConfig, PasswordResetService, PgPasswordResetRepository,
    PgUserRepository, UserService, migrate,
};
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://dream:dream@localhost:5432/dream".to_owned());
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;
    migrate(&pool).await?;

    let user_repo = PgUserRepository::new(pool.clone());
    let token_repo = PgPasswordResetRepository::new(pool);
    let users = UserService::new(user_repo.clone());
    let email = format!("reset-{}@example.com", Uuid::new_v4().simple());
    users.register(&email, "initial-password-123").await?;

    let config = PasswordResetConfig::new("https://app.example.com/reset-password");

    if let Ok(smtp_host) = env::var("SMTP_HOST")
        && !smtp_host.trim().is_empty()
    {
        let port: u16 = env::var("SMTP_PORT")
            .unwrap_or_else(|_| "1025".to_owned())
            .parse()?;
        let from = env::var("SMTP_FROM").unwrap_or_else(|_| "no-reply@example.com".to_owned());
        let smtp_cfg = SmtpConfig::new(smtp_host, port, from).with_tls(SmtpTlsMode::None);
        let smtp_sender = SmtpEmailSender::new(&smtp_cfg)?;
        let service = PasswordResetService::new(user_repo, token_repo, smtp_sender, config);
        service.request_password_reset(&email).await?;
        tracing::info!(%email, "dispatched password reset email via SMTP");
        return Ok(());
    }

    // Default local demo using MockEmailSender.
    let mock_sender = MockEmailSender::new();
    let service = PasswordResetService::new(user_repo, token_repo, mock_sender.clone(), config);
    service.request_password_reset(&email).await?;

    let message = mock_sender
        .last_message()?
        .context("expected mock sender to capture reset email")?;
    let (_, after_token) = message
        .text_body
        .split_once("?token=")
        .context("reset link should include ?token=")?;
    let raw_token = after_token
        .split_whitespace()
        .next()
        .context("token should follow ?token=")?;

    service
        .reset_password(raw_token, "updated-strong-password-456")
        .await?;

    let authed = users
        .login(LoginIdentifier::email(email), "updated-strong-password-456")
        .await?;
    tracing::info!(user_id = authed.id, "password reset and login verified");
    Ok(())
}
