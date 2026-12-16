use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use crate::NewUser;
use crate::User;
use crate::UserError;
use crate::UserRepository;

#[derive(Debug, Default)]
struct StoreState {
    next_id: i64,
    users_by_id: HashMap<i64, User>,
    id_by_uuid: HashMap<Uuid, i64>,
    id_by_email: HashMap<String, i64>,
}

/// Thread-safe in-memory [`UserRepository`] intended for unit tests and local prototyping.
#[derive(Debug, Default, Clone)]
pub struct InMemoryUserRepository {
    // Arc allows cloning the repository handle cheaply across tasks/services.
    state: Arc<RwLock<StoreState>>,
}

impl InMemoryUserRepository {
    /// Creates an empty in-memory user store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl UserRepository for InMemoryUserRepository {
    async fn create(&self, new_user: NewUser) -> Result<User, UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory user repository lock poisoned".to_owned())
        })?;

        let email_key = new_user.email.to_ascii_lowercase();
        if guard.id_by_email.contains_key(&email_key) {
            return Err(UserError::EmailAlreadyExists);
        }

        guard.next_id += 1;
        let id = guard.next_id;
        let uuid = Uuid::new_v4();
        let now = Utc::now();

        let user = User {
            id,
            uuid,
            email: email_key.clone(),
            password_hash: new_user.password_hash,
            created_at: now,
            updated_at: now,
        };

        guard.id_by_uuid.insert(uuid, id);
        guard.id_by_email.insert(email_key, id);
        // Cloning the stored record to return an owned copy to the caller.
        guard.users_by_id.insert(id, user.clone());

        Ok(user)
    }

    async fn find_by_id(&self, id: i64) -> Result<Option<User>, UserError> {
        let guard = self.state.read().map_err(|_| {
            UserError::Internal("in-memory user repository lock poisoned".to_owned())
        })?;
        Ok(guard.users_by_id.get(&id).cloned())
    }

    async fn find_by_uuid(&self, uuid: Uuid) -> Result<Option<User>, UserError> {
        let guard = self.state.read().map_err(|_| {
            UserError::Internal("in-memory user repository lock poisoned".to_owned())
        })?;
        let Some(&id) = guard.id_by_uuid.get(&uuid) else {
            return Ok(None);
        };
        Ok(guard.users_by_id.get(&id).cloned())
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<User>, UserError> {
        let guard = self.state.read().map_err(|_| {
            UserError::Internal("in-memory user repository lock poisoned".to_owned())
        })?;
        let email_key = email.trim().to_ascii_lowercase();
        let Some(&id) = guard.id_by_email.get(&email_key) else {
            return Ok(None);
        };
        Ok(guard.users_by_id.get(&id).cloned())
    }

    async fn update_password(&self, user_id: i64, password_hash: &str) -> Result<(), UserError> {
        let mut guard = self.state.write().map_err(|_| {
            UserError::Internal("in-memory user repository lock poisoned".to_owned())
        })?;
        let Some(user) = guard.users_by_id.get_mut(&user_id) else {
            return Err(UserError::UserNotFound);
        };
        user.password_hash = password_hash.to_owned();
        user.updated_at = Utc::now();
        Ok(())
    }
}
