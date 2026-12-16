use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Subset of a Stripe Product object returned by the Stripe API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeProduct {
    /// Stripe Product identifier (`prod_...`).
    pub id: String,
    /// Product display name.
    pub name: String,
    /// Optional product description.
    pub description: Option<String>,
    /// Whether the product is currently active.
    #[serde(default)]
    pub active: bool,
    /// Arbitrary key-value metadata attached to the product.
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}
