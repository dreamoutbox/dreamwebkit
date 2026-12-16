use std::fmt;

use crate::{StripeService, WebhookDispatcher};

/// Axum state passed to [`crate::axum::stripe_webhook_handler`].
#[derive(Clone)]
pub struct WebhookState {
    webhook_secret: String,
    dispatcher: WebhookDispatcher,
}

impl WebhookState {
    /// Creates a [`WebhookState`] from a signing `webhook_secret` and [`WebhookDispatcher`].
    #[must_use]
    pub fn new(webhook_secret: impl Into<String>, dispatcher: WebhookDispatcher) -> Self {
        Self {
            webhook_secret: webhook_secret.into(),
            dispatcher,
        }
    }

    /// Creates a [`WebhookState`] sharing the handlers registered on `service`.
    #[must_use]
    pub fn from_service(webhook_secret: impl Into<String>, service: &StripeService) -> Self {
        Self {
            webhook_secret: webhook_secret.into(),
            // Cloning WebhookDispatcher clones only the inner Arc handle.
            dispatcher: service.webhook_dispatcher().clone(),
        }
    }

    /// Returns the webhook signing secret (`whsec_...`).
    #[must_use]
    pub fn webhook_secret(&self) -> &str {
        &self.webhook_secret
    }

    /// Returns a reference to the underlying [`WebhookDispatcher`].
    #[must_use]
    pub fn dispatcher(&self) -> &WebhookDispatcher {
        &self.dispatcher
    }
}

impl fmt::Debug for WebhookState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WebhookState")
            .field("webhook_secret", &"[REDACTED]")
            .field("dispatcher", &self.dispatcher)
            .finish()
    }
}
