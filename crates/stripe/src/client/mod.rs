//! HTTP client and high-level Stripe API service.

mod stripe_list;
mod stripe_service;

pub use stripe_list::StripeList;
pub use stripe_service::StripeService;
