//! Stripe payments, refunds, webhooks, and optional subscriptions.

#[cfg(feature = "axum")]
pub mod axum;
mod checkout;
mod client;
mod error;
mod price;
mod product;
mod refund;
mod webhook;

#[cfg(feature = "subscription")]
pub mod subscription;

pub use checkout::{CheckoutSessionRequest, CheckoutSessionResponse, DEFAULT_CURRENCY};
pub use client::{StripeList, StripeService};
pub use error::StripeError;
pub use price::{
    BillingInterval, CreatePriceRequest, ListPricesRequest, PriceRecurring, StripePrice,
    UpdatePriceRequest,
};
pub use product::{CreateProductRequest, ListProductsRequest, StripeProduct, UpdateProductRequest};
pub use refund::{RefundReason, RefundRequest, RefundResponse};
pub use webhook::{
    DEFAULT_TIMESTAMP_TOLERANCE_SECS, EventType, WebhookDispatcher, WebhookEvent,
    sign_webhook_payload, verify_webhook_signature,
};
