use chrono::{Duration, Utc};
use dreamwebkit_email::{EmailMessage, EmailSender};
use tokio::task;

use crate::PasswordResetConfig;
use crate::PasswordResetRepository;
use crate::UserError;
use crate::UserRepository;
use crate::credential::{
    generate_random_token, hash_password, hash_token, normalize_and_validate_email,
    validate_password,
};

/// Orchestrates forgot-password email dispatch and single-use password reset completion.
#[derive(Debug, Clone)]
pub struct PasswordResetService<U, R, E> {
    users: U,
    tokens: R,
    email_sender: E,
    config: PasswordResetConfig,
}

impl<U, R, E> PasswordResetService<U, R, E> {
    /// Creates a new [`PasswordResetService`].
    #[must_use]
    pub fn new(users: U, tokens: R, email_sender: E, config: PasswordResetConfig) -> Self {
        Self {
            users,
            tokens,
            email_sender,
            config,
        }
    }

    /// Returns a reference to the configured [`PasswordResetConfig`].
    #[must_use]
    pub fn config(&self) -> &PasswordResetConfig {
        &self.config
    }
}

impl<U, R, E> PasswordResetService<U, R, E>
where
    U: UserRepository,
    R: PasswordResetRepository,
    E: EmailSender,
{
    /// Initiates a password reset for `email` without leaking whether an account exists.
    ///
    /// If no matching account exists (or the email is malformed), returns `Ok(())` without
    /// sending any email. Otherwise generates a single-use token, stores its SHA-256 hash,
    /// and delivers a reset link through [`EmailSender`].
    pub async fn request_password_reset(&self, email: &str) -> Result<(), UserError> {
        let Ok(normalized) = normalize_and_validate_email(email) else {
            return Ok(());
        };

        let Some(user) = self.users.find_by_email(&normalized).await? else {
            return Ok(());
        };

        let ttl_chrono = Duration::from_std(self.config.ttl)
            .map_err(|err| UserError::InvalidToken(format!("reset ttl out of range: {err}")))?;
        let expires_at = Utc::now() + ttl_chrono;
        let raw_token = generate_random_token();
        let token_hash = hash_token(&raw_token);

        self.tokens.create(user.id, &token_hash, expires_at).await?;

        let reset_url = self.config.build_reset_url(&raw_token);
        let text_body = format!(
            "We received a request to reset your password.\n\n\
             Open the link below to set a new password:\n{reset_url}\n\n\
             If you did not request this, you can safely ignore this email."
        );
        let html_body = format!(
            "<p>We received a request to reset your password.</p>\
             <p><a href=\"{reset_url}\">Reset your password</a></p>\
             <p>If you did not request this, you can safely ignore this email.</p>"
        );

        let message = EmailMessage::new(user.email, self.config.subject.clone(), text_body)
            .with_html_body(html_body);

        self.email_sender.send(message).await?;
        tracing::info!(user_id = user.id, "sent password reset email");
        Ok(())
    }

    /// Consumes `raw_token` and updates the owning user's password to `new_password`.
    ///
    /// Validates `new_password` before consuming the token so weak passwords do not burn
    /// the reset link. Returns the updated `user_id` on success.
    pub async fn reset_password(
        &self,
        raw_token: &str,
        new_password: &str,
    ) -> Result<i64, UserError> {
        validate_password(new_password)?;

        if raw_token.trim().is_empty() {
            return Err(UserError::InvalidToken("empty reset token".to_owned()));
        }

        let token_hash = hash_token(raw_token);
        let now = Utc::now();

        let consumed = self.tokens.consume_valid_token(&token_hash, now).await?;
        let Some(token) = consumed else {
            return Err(self.classify_invalid_token(&token_hash, now).await?);
        };

        let password_owned = new_password.to_owned();
        let new_hash = task::spawn_blocking(move || hash_password(&password_owned))
            .await
            .map_err(|err| UserError::Internal(format!("password hashing task failed: {err}")))??;

        self.users.update_password(token.user_id, &new_hash).await?;
        tracing::info!(user_id = token.user_id, "completed password reset");
        Ok(token.user_id)
    }

    async fn classify_invalid_token(
        &self,
        token_hash: &str,
        now: chrono::DateTime<Utc>,
    ) -> Result<UserError, UserError> {
        let Some(existing) = self.tokens.find_by_token_hash(token_hash).await? else {
            return Ok(UserError::InvalidToken("reset token not found".to_owned()));
        };
        if existing.used_at.is_some() {
            return Ok(UserError::ResetTokenAlreadyUsed);
        }
        if existing.expires_at <= now {
            return Ok(UserError::TokenExpired);
        }
        Ok(UserError::InvalidToken("reset token invalid".to_owned()))
    }
}
