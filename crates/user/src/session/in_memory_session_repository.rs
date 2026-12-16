use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::Session;
use crate::SessionRepository;
use crate::UserError;

#[derive(Debug, Default)]
struct SessionStoreState {
    next_id: i64,
    by_hash: HashMap<String, Session>,
}

/// Thread-safe in-memory [`SessionRepository`] for unit tests.
#[derive(Debug, Default, Clone)]
pub struct InMemorySessionRepository {
    // Arc enables cheap cloning of the repository handle across services and middleware.
    state: Arc<RwLock<SessionStoreState>>,
}

impl InMemorySessionRepository {
    /// Creates an empty in-memory session repository.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SessionRepository for InMemorySessionRepository {
    async fn create(
        &self,
        user_id: i64,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<Session, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory session repository lock poisoned".to_owned())
        })?;

        guard.next_id += 1;
        let session = Session {
            id: guard.next_id,
            user_id,
            token_hash: token_hash.to_owned(),
            expires_at,
            created_at: Utc::now(),
        };

        // Cloning the session so the store retains its copy while returning an owned value.
        guard.by_hash.insert(token_hash.to_owned(), session.clone());
        Ok(session)
    }

    async fn find_by_token_hash(&self, token_hash: &str) -> Result<Option<Session>, UserError> {
        let guard = self.state.read().map_err(|_| {
            UserError::Internal("in-memory session repository lock poisoned".to_owned())
        })?;
        Ok(guard.by_hash.get(token_hash).cloned())
    }

    async fn delete_by_token_hash(&self, token_hash: &str) -> Result<(), UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory session repository lock poisoned".to_owned())
        })?;
        guard.by_hash.remove(token_hash);
        Ok(())
    }

    async fn delete_all_for_user(&self, user_id: i64) -> Result<u64, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory session repository lock poisoned".to_owned())
        })?;
        let before = guard.by_hash.len();
        guard
            .by_hash
            .retain(|_, session| session.user_id != user_id);
        Ok((before - guard.by_hash.len()) as u64)
    }

    async fn delete_expired(&self, now: DateTime<Utc>) -> Result<u64, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory session repository lock poisoned".to_owned())
        })?;
        let before = guard.by_hash.len();
        guard.by_hash.retain(|_, session| session.expires_at > now);
        Ok((before - guard.by_hash.len()) as u64)
    }
}
