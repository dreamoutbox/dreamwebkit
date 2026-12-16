/// Filter and pagination parameters for listing Stripe Products (`GET /v1/products`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListProductsRequest {
    /// Filter by whether products are active.
    pub active: Option<bool>,
    /// Maximum number of products to return (`1..=100`).
    pub limit: Option<u8>,
    /// Cursor product ID (`prod_...`) for forward pagination.
    pub starting_after: Option<String>,
}
