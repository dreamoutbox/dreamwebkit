//! One-time payment Stripe Checkout session request and response types.

mod checkout_session_request;
mod checkout_session_response;

/// Default ISO 4217 currency code (`"usd"`).
pub const DEFAULT_CURRENCY: &str = "usd";

pub use checkout_session_request::CheckoutSessionRequest;
pub use checkout_session_response::CheckoutSessionResponse;
