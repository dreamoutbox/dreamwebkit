use std::collections::BTreeMap;

/// Parameters for updating a Stripe Product (`POST /v1/products/{id}`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateProductRequest {
    /// Updated product display name (must be non-empty when provided).
    pub name: Option<String>,
    /// Updated product description.
    pub description: Option<String>,
    /// Updated availability flag (`Some(false)` archives the product).
    pub active: Option<bool>,
    /// Metadata key-value pairs to set or update on the product.
    pub metadata: BTreeMap<String, String>,
    /// Optional `Idempotency-Key` header for safe retries.
    pub idempotency_key: Option<String>,
}
