use std::collections::BTreeMap;

use crate::RefundReason;

/// Parameters for issuing a full or partial Stripe refund.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefundRequest {
    /// Stripe PaymentIntent ID (`pi_...`) or Charge ID (`ch_...`).
    pub payment_id: String,
    /// Optional refund amount in smallest currency unit; `None` issues a full refund.
    pub amount_cents: Option<i64>,
    /// Optional standardized refund reason.
    pub reason: Option<RefundReason>,
    /// Optional `Idempotency-Key` header value to prevent duplicate refunds on retry.
    pub idempotency_key: Option<String>,
    /// Optional key-value metadata stored on the Stripe refund object.
    pub metadata: BTreeMap<String, String>,
}
