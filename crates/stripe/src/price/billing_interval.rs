use serde::{Deserialize, Serialize};

/// Recurring billing frequency supported by Stripe Prices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillingInterval {
    /// Billed daily (`day`).
    Day,
    /// Billed weekly (`week`).
    Week,
    /// Billed monthly (`month`).
    Month,
    /// Billed yearly (`year`).
    Year,
}

impl BillingInterval {
    /// Returns the form-encoded string expected by the Stripe API.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }
}
