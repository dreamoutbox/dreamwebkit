//! Stripe payments, refunds, webhooks, and optional subscriptions.

mod checkout;
mod client;
mod error;
mod refund;

#[cfg(feature = "subscription")]
pub mod subscription;

pub use checkout::{CheckoutSessionRequest, CheckoutSessionResponse, DEFAULT_CURRENCY};
pub use client::StripeService;
pub use error::StripeError;
pub use refund::{RefundReason, RefundRequest, RefundResponse};
