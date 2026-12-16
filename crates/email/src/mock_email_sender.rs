use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::EmailError;
use crate::EmailMessage;
use crate::EmailSender;

/// In-memory [`EmailSender`] that records all sent messages for inspection in tests.
#[derive(Debug, Default, Clone)]
pub struct MockEmailSender {
    // Arc allows sharing recorded messages between the service and test assertions.
    sent: Arc<Mutex<Vec<EmailMessage>>>,
}

impl MockEmailSender {
    /// Creates an empty [`MockEmailSender`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of all recorded messages in send order.
    pub fn sent_messages(&self) -> Result<Vec<EmailMessage>, EmailError> {
        let guard = self
            .sent
            .lock()
            .map_err(|_| EmailError::Internal("mock email sender lock poisoned".to_owned()))?;
        // Cloning recorded messages to release the lock before returning.
        Ok(guard.clone())
    }

    /// Returns the most recently sent message, if any.
    pub fn last_message(&self) -> Result<Option<EmailMessage>, EmailError> {
        let guard = self
            .sent
            .lock()
            .map_err(|_| EmailError::Internal("mock email sender lock poisoned".to_owned()))?;
        Ok(guard.last().cloned())
    }

    /// Clears all recorded messages.
    pub fn clear(&self) -> Result<(), EmailError> {
        let mut guard = self
            .sent
            .lock()
            .map_err(|_| EmailError::Internal("mock email sender lock poisoned".to_owned()))?;
        guard.clear();
        Ok(())
    }
}

#[async_trait]
impl EmailSender for MockEmailSender {
    async fn send(&self, message: EmailMessage) -> Result<(), EmailError> {
        let mut guard = self
            .sent
            .lock()
            .map_err(|_| EmailError::Internal("mock email sender lock poisoned".to_owned()))?;
        guard.push(message);
        Ok(())
    }
}
