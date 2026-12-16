use thiserror::Error;

/// Errors returned by Stripe API calls, webhook verification, and subscription operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum StripeError {
    /// Request parameters failed local validation before calling Stripe.
    #[error("invalid stripe request: {0}")]
    InvalidRequest(String),

    /// Transport or HTTP client failure while communicating with Stripe.
    #[error("stripe http error: {0}")]
    Http(#[from] reqwest::Error),

    /// Non-2xx response returned by the Stripe API.
    #[error("stripe api error (status {status}): {message}")]
    Api {
        /// HTTP status code returned by Stripe.
        status: u16,
        /// Optional Stripe error type (for example `invalid_request_error`).
        error_type: Option<String>,
        /// Optional Stripe error code (for example `charge_already_refunded`).
        code: Option<String>,
        /// Human-readable error message from Stripe.
        message: String,
    },

    /// JSON response or webhook payload parsing failed.
    #[error("failed to parse stripe payload: {0}")]
    Deserialize(#[from] serde_json::Error),

    /// Stripe webhook signature header is missing, malformed, stale, or failed HMAC verification.
    #[error("invalid stripe webhook signature: {0}")]
    InvalidSignature(String),

    /// A registered webhook event handler returned an error.
    #[error("stripe webhook handler failed: {0}")]
    WebhookHandler(String),

    /// Underlying PostgreSQL error while persisting or syncing subscriptions.
    #[cfg(feature = "subscription")]
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}
