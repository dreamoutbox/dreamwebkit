/// Filter and pagination parameters for listing Stripe Prices (`GET /v1/prices`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListPricesRequest {
    /// Filter by owning Stripe Product ID (`prod_...`).
    pub product_id: Option<String>,
    /// Filter by whether prices are active.
    pub active: Option<bool>,
    /// Filter by exact price lookup key (`lookup_keys[0]`).
    pub lookup_key: Option<String>,
    /// Maximum number of prices to return (`1..=100`).
    pub limit: Option<u8>,
    /// Cursor price ID (`price_...`) for forward pagination.
    pub starting_after: Option<String>,
}
