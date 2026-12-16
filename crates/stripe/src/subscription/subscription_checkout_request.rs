use std::collections::BTreeMap;

/// Parameters for creating a Stripe Checkout session in `subscription` mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionCheckoutRequest {
    /// Caller's internal reference (for example `user.id.to_string()`).
    pub client_reference_id: Option<String>,
    /// Existing Stripe Customer ID (`cus_...`), if already created.
    pub customer_id: Option<String>,
    /// Customer email pre-filled when `customer_id` is not provided.
    pub customer_email: Option<String>,
    /// Pre-created Stripe Price ID (`price_...`) for the recurring plan.
    pub price_id: String,
    /// Subscription quantity (default: `1`).
    pub quantity: u64,
    /// Optional free trial length in days.
    pub trial_period_days: Option<u32>,
    /// URL Stripe redirects to after successful checkout.
    pub success_url: String,
    /// URL Stripe redirects to when the customer cancels checkout.
    pub cancel_url: String,
    /// Metadata attached to both the checkout session and created subscription.
    pub metadata: BTreeMap<String, String>,
    /// Optional Stripe `Idempotency-Key` header.
    pub idempotency_key: Option<String>,
}

impl Default for SubscriptionCheckoutRequest {
    fn default() -> Self {
        Self {
            client_reference_id: None,
            customer_id: None,
            customer_email: None,
            price_id: String::new(),
            quantity: 1,
            trial_period_days: None,
            success_url: String::new(),
            cancel_url: String::new(),
            metadata: BTreeMap::new(),
            idempotency_key: None,
        }
    }
}
