use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::PasswordResetRepository;
use crate::PasswordResetToken;
use crate::UserError;

#[derive(Debug, Default)]
struct ResetStoreState {
    next_id: i64,
    by_hash: HashMap<String, PasswordResetToken>,
}

/// Thread-safe in-memory [`PasswordResetRepository`] for unit tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryPasswordResetRepository {
    // Arc enables sharing the in-memory store across service clones and test handles.
    state: Arc<RwLock<ResetStoreState>>,
}

impl InMemoryPasswordResetRepository {
    /// Creates an empty in-memory reset-token store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl PasswordResetRepository for InMemoryPasswordResetRepository {
    async fn create(
        &self,
        user_id: i64,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<PasswordResetToken, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory password reset repository lock poisoned".to_owned())
        })?;

        guard.next_id += 1;
        let token = PasswordResetToken {
            id: guard.next_id,
            user_id,
            token_hash: token_hash.to_owned(),
            expires_at,
            used_at: None,
            created_at: Utc::now(),
        };

        // Cloning token so the map retains ownership while returning an owned copy.
        guard.by_hash.insert(token_hash.to_owned(), token.clone());
        Ok(token)
    }

    async fn consume_valid_token(
        &self,
        token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<PasswordResetToken>, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory password reset repository lock poisoned".to_owned())
        })?;

        let Some(token) = guard.by_hash.get_mut(token_hash) else {
            return Ok(None);
        };
        if token.used_at.is_some() || token.expires_at <= now {
            return Ok(None);
        }

        token.used_at = Some(now);
        // Cloning updated record before dropping the write guard.
        Ok(Some(token.clone()))
    }

    async fn find_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<PasswordResetToken>, UserError> {
        let guard = self.state.read().map_err(|_| {
            UserError::Internal("in-memory password reset repository lock poisoned".to_owned())
        })?;
        Ok(guard.by_hash.get(token_hash).cloned())
    }

    async fn delete_for_user(&self, user_id: i64) -> Result<u64, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory password reset repository lock poisoned".to_owned())
        })?;
        let before = guard.by_hash.len();
        guard.by_hash.retain(|_, token| token.user_id != user_id);
        Ok((before - guard.by_hash.len()) as u64)
    }
}
