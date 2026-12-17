use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::PriceRecurring;

/// Subset of a Stripe Price object returned by the Stripe API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripePrice {
    /// Stripe Price identifier (`price_...`).
    pub id: String,
    /// Owning Stripe Product identifier (`prod_...`).
    pub product: String,
    /// Three-letter ISO currency code.
    pub currency: String,
    /// Unit price in the smallest currency unit, if fixed-amount pricing is used.
    pub unit_amount: Option<i64>,
    /// Whether the price can be used for new purchases.
    #[serde(default)]
    pub active: bool,
    /// Optional internal price label.
    pub nickname: Option<String>,
    /// Optional lookup key.
    pub lookup_key: Option<String>,
    /// Recurring billing configuration, or `None` for one-time prices.
    pub recurring: Option<PriceRecurring>,
    /// Arbitrary key-value metadata attached to the price.
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}
