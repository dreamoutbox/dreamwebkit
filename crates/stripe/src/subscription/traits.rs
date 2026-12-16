use async_trait::async_trait;

use crate::StripeError;
use crate::subscription::{SubscriptionRecord, SubscriptionStatus, UpsertSubscription};

/// Persistence abstraction for storing and synchronizing Stripe subscriptions.
#[async_trait]
pub trait SubscriptionRepository: Send + Sync {
    /// Inserts a subscription or updates it when `stripe_subscription_id` already exists.
    async fn upsert(&self, input: &UpsertSubscription) -> Result<SubscriptionRecord, StripeError>;

    /// Looks up a local subscription record by Stripe Subscription ID (`sub_...`).
    async fn find_by_stripe_id(
        &self,
        stripe_subscription_id: &str,
    ) -> Result<Option<SubscriptionRecord>, StripeError>;

    /// Lists all local subscriptions belonging to `user_id`.
    async fn find_by_user_id(&self, user_id: i64) -> Result<Vec<SubscriptionRecord>, StripeError>;

    /// Updates only the status of an existing subscription matched by `stripe_subscription_id`.
    async fn update_status_by_stripe_id(
        &self,
        stripe_subscription_id: &str,
        status: SubscriptionStatus,
    ) -> Result<Option<SubscriptionRecord>, StripeError>;
}
