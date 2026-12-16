use serde::{Deserialize, Serialize};

/// Subset of fields returned by Stripe when creating a refund.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefundResponse {
    /// Stripe Refund identifier (`re_...`).
    pub id: String,
    /// Refunded amount in smallest currency unit.
    pub amount: i64,
    /// Three-letter ISO currency code.
    pub currency: String,
    /// Refund status (`pending`, `succeeded`, `failed`, `canceled`).
    pub status: Option<String>,
    /// Associated PaymentIntent ID, if any.
    pub payment_intent: Option<String>,
    /// Associated Charge ID, if any.
    pub charge: Option<String>,
    /// Recorded refund reason, if any.
    pub reason: Option<String>,
}
