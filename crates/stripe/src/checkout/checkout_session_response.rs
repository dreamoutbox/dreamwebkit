use serde::{Deserialize, Serialize};

/// Subset of fields returned when creating a Stripe Checkout session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckoutSessionResponse {
    /// Stripe Checkout Session identifier (`cs_...`).
    pub id: String,
    /// Hosted Stripe Checkout URL to redirect the customer to.
    pub url: Option<String>,
    /// Session status (`open`, `complete`, `expired`).
    pub status: Option<String>,
    /// Payment status (`paid`, `unpaid`, `no_payment_required`).
    pub payment_status: Option<String>,
}
