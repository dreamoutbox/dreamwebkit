use serde::{Deserialize, Serialize};

use crate::subscription::SubscriptionStatus;

/// Subset of a Stripe Subscription object returned by the Stripe Billing API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeSubscription {
    /// Stripe Subscription ID (`sub_...`).
    pub id: String,
    /// Owning Stripe Customer ID (`cus_...`).
    pub customer: String,
    /// Current lifecycle status.
    pub status: SubscriptionStatus,
    /// Whether the subscription is scheduled to cancel at the end of the current period.
    #[serde(default)]
    pub cancel_at_period_end: bool,
    /// End of the current billing period as a Unix timestamp in seconds.
    pub current_period_end: Option<i64>,
    /// Line items attached to the subscription.
    #[serde(default)]
    pub items: StripeSubscriptionItems,
}

/// Paginated items list nested inside [`StripeSubscription`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeSubscriptionItems {
    /// Individual subscription items.
    #[serde(default)]
    pub data: Vec<StripeSubscriptionItem>,
}

/// Single subscription item nested inside [`StripeSubscriptionItems`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeSubscriptionItem {
    /// Subscription item ID (`si_...`), required when updating a subscription's price.
    pub id: String,
    /// Price attached to this item.
    pub price: Option<StripeSubscriptionPrice>,
}

/// Minimal price descriptor nested inside [`StripeSubscriptionItem`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeSubscriptionPrice {
    /// Stripe Price ID (`price_...`).
    pub id: String,
}

impl StripeSubscription {
    /// Returns the first subscription item ID (`si_...`), if present.
    #[must_use]
    pub fn first_item_id(&self) -> Option<&str> {
        self.items.data.first().map(|item| item.id.as_str())
    }

    /// Returns the first price ID (`price_...`), if present.
    #[must_use]
    pub fn first_price_id(&self) -> Option<&str> {
        self.items
            .data
            .first()
            .and_then(|item| item.price.as_ref())
            .map(|price| price.id.as_str())
    }
}
