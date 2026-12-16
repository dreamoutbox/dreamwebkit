/// Parameters for opening a Stripe Billing Customer Portal session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomerPortalRequest {
    /// Stripe Customer ID (`cus_...`).
    pub customer_id: String,
    /// URL to return the customer to after leaving the portal.
    pub return_url: String,
}
