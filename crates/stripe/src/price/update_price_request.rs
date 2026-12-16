use std::collections::BTreeMap;

/// Parameters for updating mutable fields on a Stripe Price (`POST /v1/prices/{id}`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdatePriceRequest {
    /// Updated availability flag (`Some(false)` archives the price).
    pub active: Option<bool>,
    /// Updated internal label for the price.
    pub nickname: Option<String>,
    /// Updated lookup key for retrieving this price across environments.
    pub lookup_key: Option<String>,
    /// Metadata key-value pairs to set or update on the price.
    pub metadata: BTreeMap<String, String>,
    /// Optional `Idempotency-Key` header for safe retries.
    pub idempotency_key: Option<String>,
}
