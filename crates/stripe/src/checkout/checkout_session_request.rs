use std::collections::BTreeMap;

use crate::DEFAULT_CURRENCY;

/// Parameters for creating a one-time payment Stripe Checkout session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutSessionRequest {
    /// Caller's internal reference (for example an order or user ID).
    pub client_reference_id: Option<String>,
    /// Three-letter lowercase ISO currency code (default: [`DEFAULT_CURRENCY`]).
    pub currency: String,
    /// Optional customer email pre-filled in Stripe Checkout.
    pub customer_email: Option<String>,
    /// Display name of the product line item.
    pub product_name: String,
    /// Optional description shown below the product name.
    pub description: Option<String>,
    /// Unit price in the smallest currency unit (for example cents for USD).
    pub amount_cents: i64,
    /// Line item quantity (default: `1`).
    pub quantity: u64,
    /// URL Stripe redirects to after successful payment.
    pub success_url: String,
    /// URL Stripe redirects to when the customer cancels checkout.
    pub cancel_url: String,
    /// Arbitrary key-value pairs attached to both the session and underlying payment intent.
    pub metadata: BTreeMap<String, String>,
    /// Optional Stripe `Idempotency-Key` header to safely retry requests.
    pub idempotency_key: Option<String>,
}

impl Default for CheckoutSessionRequest {
    fn default() -> Self {
        Self {
            client_reference_id: None,
            currency: DEFAULT_CURRENCY.to_owned(),
            customer_email: None,
            product_name: String::new(),
            description: None,
            amount_cents: 0,
            quantity: 1,
            success_url: String::new(),
            cancel_url: String::new(),
            metadata: BTreeMap::new(),
            idempotency_key: None,
        }
    }
}
