/// Parameters for switching an existing subscription to a different Stripe Price ID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangePlanRequest {
    /// Stripe Subscription ID (`sub_...`).
    pub subscription_id: String,
    /// Target Stripe Price ID (`price_...`).
    pub new_price_id: String,
    /// Optional new seat/unit quantity.
    pub quantity: Option<u64>,
    /// Optional Stripe `proration_behavior` (`create_prorations`, `none`, `always_invoice`).
    pub proration_behavior: Option<String>,
}
