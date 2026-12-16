use serde::{Deserialize, Serialize};

use crate::BillingInterval;

/// Recurring billing configuration attached to a Stripe Price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PriceRecurring {
    /// Billing frequency (`day`, `week`, `month`, `year`).
    pub interval: BillingInterval,
    /// Number of intervals between billings (`None` lets Stripe default to `1`).
    pub interval_count: Option<u32>,
}

impl PriceRecurring {
    /// Creates a recurring schedule billed once per `interval`.
    #[must_use]
    pub const fn new(interval: BillingInterval) -> Self {
        Self {
            interval,
            interval_count: None,
        }
    }
}
