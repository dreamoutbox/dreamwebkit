use std::collections::HashMap;
use std::error::Error as StdError;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, RwLock};

use crate::EventType;
use crate::StripeError;
use crate::WebhookEvent;
use crate::webhook::{DEFAULT_TIMESTAMP_TOLERANCE_SECS, verify_webhook_signature};

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
type HandlerResult = Result<(), Box<dyn StdError + Send + Sync>>;
type HandlerFn = dyn Fn(WebhookEvent) -> BoxFuture<'static, HandlerResult> + Send + Sync;

/// Registry that verifies incoming Stripe webhooks and dispatches them to async handlers.
#[derive(Clone)]
pub struct WebhookDispatcher {
    // Arc<RwLock<...>> lets callers register handlers and cheaply share the dispatcher across routes.
    handlers: Arc<RwLock<HashMap<EventType, Vec<Arc<HandlerFn>>>>>,
    timestamp_tolerance_secs: i64,
}

impl Default for WebhookDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl WebhookDispatcher {
    /// Creates an empty [`WebhookDispatcher`] with Stripe's default 300-second replay tolerance.
    #[must_use]
    pub fn new() -> Self {
        Self {
            handlers: Arc::new(RwLock::new(HashMap::new())),
            timestamp_tolerance_secs: DEFAULT_TIMESTAMP_TOLERANCE_SECS,
        }
    }

    /// Overrides the allowed clock skew / replay tolerance in seconds.
    #[must_use]
    pub const fn with_timestamp_tolerance_secs(mut self, tolerance_secs: i64) -> Self {
        self.timestamp_tolerance_secs = tolerance_secs;
        self
    }

    /// Registers an async handler invoked whenever an event matching `event_type` arrives.
    pub fn on_event<F, Fut, E>(&self, event_type: EventType, handler: F)
    where
        F: Fn(WebhookEvent) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), E>> + Send + 'static,
        E: Into<Box<dyn StdError + Send + Sync>> + 'static,
    {
        let wrapped: Arc<HandlerFn> = Arc::new(move |event: WebhookEvent| {
            let fut = handler(event);
            Box::pin(async move { fut.await.map_err(Into::into) })
        });

        if let Ok(mut guard) = self.handlers.write() {
            guard.entry(event_type).or_default().push(wrapped);
        }
    }

    /// Verifies `signature_header` against `secret` and `payload`, parses the event,
    /// and invokes all handlers registered for its [`EventType`].
    pub async fn handle_webhook(
        &self,
        secret: &str,
        signature_header: &str,
        payload: &[u8],
    ) -> Result<WebhookEvent, StripeError> {
        verify_webhook_signature(
            secret,
            signature_header,
            payload,
            self.timestamp_tolerance_secs,
        )?;

        let event = WebhookEvent::from_stripe_json(payload)?;

        let matching_handlers = {
            let guard = self.handlers.read().map_err(|_| {
                StripeError::WebhookHandler("webhook dispatcher lock poisoned".to_owned())
            })?;
            guard.get(&event.event_type).cloned().unwrap_or_default()
        };

        tracing::info!(
            event_id = %event.id,
            event_type = %event.event_type,
            handler_count = matching_handlers.len(),
            "dispatching stripe webhook event"
        );

        for handler in matching_handlers {
            // Cloning the normalized event so each registered handler receives an owned value.
            if let Err(err) = handler(event.clone()).await {
                return Err(StripeError::WebhookHandler(err.to_string()));
            }
        }

        Ok(event)
    }
}

impl fmt::Debug for WebhookDispatcher {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.handlers.read().map(|guard| guard.len()).unwrap_or(0);
        formatter
            .debug_struct("WebhookDispatcher")
            .field("registered_event_types", &count)
            .field("timestamp_tolerance_secs", &self.timestamp_tolerance_secs)
            .finish()
    }
}
