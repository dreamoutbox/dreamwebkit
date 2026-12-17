use std::collections::BTreeMap;

use crate::{DEFAULT_CURRENCY, PriceRecurring};

/// Parameters for creating a Stripe Price (`POST /v1/prices`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatePriceRequest {
    /// Owning Stripe Product ID (`prod_...`, required).
    pub product_id: String,
    /// Three-letter lowercase ISO currency code (default: [`DEFAULT_CURRENCY`]).
    pub currency: String,
    /// Unit price in the smallest currency unit (for example cents for USD; must be >= 0).
    pub unit_amount_cents: i64,
    /// Recurring billing configuration; `None` creates a one-time price.
    pub recurring: Option<PriceRecurring>,
    /// Optional internal label for the price.
    pub nickname: Option<String>,
    /// Optional lookup key used to retrieve prices across environments.
    pub lookup_key: Option<String>,
    /// Whether the price is active for new purchases (`None` lets Stripe default to `true`).
    pub active: Option<bool>,
    /// Arbitrary key-value metadata stored on the Stripe price.
    pub metadata: BTreeMap<String, String>,
    /// Optional `Idempotency-Key` header for safe retries.
    pub idempotency_key: Option<String>,
}

impl Default for CreatePriceRequest {
    fn default() -> Self {
        Self {
            product_id: String::new(),
            currency: DEFAULT_CURRENCY.to_owned(),
            unit_amount_cents: 0,
            recurring: None,
            nickname: None,
            lookup_key: None,
            active: None,
            metadata: BTreeMap::new(),
            idempotency_key: None,
        }
    }
}
