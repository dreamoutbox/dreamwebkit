use chrono::{DateTime, Utc};

use crate::subscription::SubscriptionStatus;

/// Payload for inserting or updating a subscription row via [`crate::subscription::SubscriptionRepository`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpsertSubscription {
    /// Foreign key referencing `users(id)`.
    pub user_id: i64,
    /// Stripe Customer ID (`cus_...`).
    pub stripe_customer_id: String,
    /// Unique Stripe Subscription ID (`sub_...`).
    pub stripe_subscription_id: String,
    /// Active Stripe Price ID (`price_...`), if known.
    pub stripe_price_id: Option<String>,
    /// Current subscription status.
    pub status: SubscriptionStatus,
    /// Whether cancellation is scheduled at period end.
    pub cancel_at_period_end: bool,
    /// End of the current billing period.
    pub current_period_end: Option<DateTime<Utc>>,
}
