use serde::{Deserialize, Serialize};

/// Standard Stripe refund reason codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefundReason {
    /// Customer was accidentally charged more than once.
    Duplicate,
    /// Payment was identified as fraudulent.
    Fraudulent,
    /// Customer requested a refund.
    RequestedByCustomer,
}

impl RefundReason {
    /// Returns the form-encoded string expected by the Stripe API.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Duplicate => "duplicate",
            Self::Fraudulent => "fraudulent",
            Self::RequestedByCustomer => "requested_by_customer",
        }
    }
}
