use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::StripeError;

/// Lifecycle states of a Stripe Billing subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SubscriptionStatus {
    /// Initial payment attempt pending.
    Incomplete,
    /// Initial payment failed and subscription expired.
    IncompleteExpired,
    /// Active free trial period.
    Trialing,
    /// Subscription is active and paid.
    Active,
    /// Latest invoice payment failed and Stripe is retrying.
    PastDue,
    /// Subscription has been canceled.
    Canceled,
    /// Invoices remain unpaid after retries exhausted.
    Unpaid,
    /// Subscription billing is paused.
    Paused,
}

impl SubscriptionStatus {
    /// Returns the Stripe status string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Incomplete => "incomplete",
            Self::IncompleteExpired => "incomplete_expired",
            Self::Trialing => "trialing",
            Self::Active => "active",
            Self::PastDue => "past_due",
            Self::Canceled => "canceled",
            Self::Unpaid => "unpaid",
            Self::Paused => "paused",
        }
    }

    /// Parses a Stripe subscription status string.
    pub fn parse(raw: &str) -> Result<Self, StripeError> {
        match raw {
            "incomplete" => Ok(Self::Incomplete),
            "incomplete_expired" => Ok(Self::IncompleteExpired),
            "trialing" => Ok(Self::Trialing),
            "active" => Ok(Self::Active),
            "past_due" => Ok(Self::PastDue),
            "canceled" => Ok(Self::Canceled),
            "unpaid" => Ok(Self::Unpaid),
            "paused" => Ok(Self::Paused),
            other => Err(StripeError::InvalidRequest(format!(
                "unknown subscription status: '{other}'"
            ))),
        }
    }
}

impl FromStr for SubscriptionStatus {
    type Err = StripeError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::parse(raw)
    }
}

impl fmt::Display for SubscriptionStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
