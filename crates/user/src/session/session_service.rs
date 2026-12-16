use chrono::{Duration, Utc};

use crate::CookieConfig;
use crate::CreatedSession;
use crate::SessionRepository;
use crate::User;
use crate::UserError;
use crate::UserRepository;
use crate::credential::{generate_random_token, hash_token};

/// Service managing opaque database-backed user sessions and cookie header formatting.
#[derive(Debug, Clone)]
pub struct SessionService<S, U> {
    sessions: S,
    users: U,
    cookie_config: CookieConfig,
}

impl<S, U> SessionService<S, U> {
    /// Creates a new [`SessionService`] with the provided repositories and [`CookieConfig`].
    #[must_use]
    pub fn new(sessions: S, users: U, cookie_config: CookieConfig) -> Self {
        Self {
            sessions,
            users,
            cookie_config,
        }
    }

    /// Returns the cookie configuration used by this service.
    #[must_use]
    pub fn cookie_config(&self) -> &CookieConfig {
        &self.cookie_config
    }

    /// Formats a `Set-Cookie` header value for a newly issued raw session token.
    #[must_use]
    pub fn set_cookie_header(&self, raw_token: &str) -> String {
        self.cookie_config.build_set_cookie_header(raw_token)
    }

    /// Formats a `Set-Cookie` header value that clears the session cookie in the browser.
    #[must_use]
    pub fn clear_cookie_header(&self) -> String {
        self.cookie_config.build_clear_cookie_header()
    }
}

impl<S: SessionRepository, U: UserRepository> SessionService<S, U> {
    /// Creates a new session for `user_id`, storing only the SHA-256 hash of the token.
    pub async fn create_session(&self, user_id: i64) -> Result<CreatedSession, UserError> {
        let ttl_chrono = Duration::from_std(self.cookie_config.ttl)
            .map_err(|err| UserError::InvalidToken(format!("session ttl out of range: {err}")))?;
        let expires_at = Utc::now() + ttl_chrono;
        let raw_token = generate_random_token();
        let token_hash = hash_token(&raw_token);

        let session = self
            .sessions
            .create(user_id, &token_hash, expires_at)
            .await?;

        tracing::info!(user_id, session_id = session.id, "created user session");
        Ok(CreatedSession { session, raw_token })
    }

    /// Validates `raw_token`, checks expiration, and loads the owning [`User`].
    pub async fn authenticate_token(&self, raw_token: &str) -> Result<User, UserError> {
        if raw_token.trim().is_empty() {
            return Err(UserError::InvalidToken("empty session token".to_owned()));
        }

        let token_hash = hash_token(raw_token);
        let Some(session) = self.sessions.find_by_token_hash(&token_hash).await? else {
            return Err(UserError::InvalidToken("session not found".to_owned()));
        };

        if session.expires_at <= Utc::now() {
            // Best-effort cleanup of expired session row; original expiry error takes precedence.
            let _ = self.sessions.delete_by_token_hash(&token_hash).await;
            return Err(UserError::TokenExpired);
        }

        self.users
            .find_by_id(session.user_id)
            .await?
            .ok_or(UserError::UserNotFound)
    }

    /// Revokes the session identified by `raw_token` (idempotent if already removed).
    pub async fn revoke_session(&self, raw_token: &str) -> Result<(), UserError> {
        if raw_token.trim().is_empty() {
            return Ok(());
        }
        let token_hash = hash_token(raw_token);
        self.sessions.delete_by_token_hash(&token_hash).await
    }

    /// Revokes every active session belonging to `user_id`.
    pub async fn revoke_all_user_sessions(&self, user_id: i64) -> Result<u64, UserError> {
        self.sessions.delete_all_for_user(user_id).await
    }
}
