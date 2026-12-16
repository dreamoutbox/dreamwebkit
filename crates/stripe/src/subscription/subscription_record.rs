use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::subscription::SubscriptionStatus;

/// Local PostgreSQL record stored in the `subscriptions` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionRecord {
    /// Internal integer primary key (`BIGINT GENERATED ALWAYS AS IDENTITY`).
    pub id: i64,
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
    /// Timestamp when the local row was created.
    pub created_at: DateTime<Utc>,
    /// Timestamp when the local row was last updated.
    pub updated_at: DateTime<Utc>,
}
