use std::collections::BTreeMap;

/// Parameters for creating a Stripe Product (`POST /v1/products`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreateProductRequest {
    /// Product display name shown to customers (required).
    pub name: String,
    /// Optional product description.
    pub description: Option<String>,
    /// Whether the product is available for purchase (`None` lets Stripe default to `true`).
    pub active: Option<bool>,
    /// Arbitrary key-value metadata stored on the Stripe product.
    pub metadata: BTreeMap<String, String>,
    /// Optional `Idempotency-Key` header for safe retries.
    pub idempotency_key: Option<String>,
}
