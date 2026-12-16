use std::collections::BTreeMap;
use std::env;

use anyhow::Result;
use dreamwebkit::stripe::{
    CheckoutSessionRequest, DEFAULT_CURRENCY, RefundReason, RefundRequest, StripeService,
};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let secret_key = env::var("STRIPE_SECRET_KEY")?;
    let svc = StripeService::new(secret_key)?;

    let mut metadata = BTreeMap::new();
    metadata.insert("order_id".to_owned(), "42".to_owned());

    let session = svc
        .create_checkout_session(&CheckoutSessionRequest {
            client_reference_id: Some("42".to_owned()),
            currency: DEFAULT_CURRENCY.to_owned(),
            customer_email: Some("buyer@example.com".to_owned()),
            product_name: "Pro Plan".to_owned(),
            description: Some("One-time license".to_owned()),
            amount_cents: 1500,
            quantity: 1,
            success_url: "https://app.example.com/success".to_owned(),
            cancel_url: "https://app.example.com/cancel".to_owned(),
            metadata,
            idempotency_key: Some("example-checkout-order-42".to_owned()),
        })
        .await?;

    tracing::info!(session_id = %session.id, url = ?session.url, "created checkout session");

    if let Ok(payment_id) = env::var("STRIPE_REFUND_PAYMENT_ID") {
        let refund = svc
            .refund(&RefundRequest {
                payment_id,
                amount_cents: Some(500),
                reason: Some(RefundReason::RequestedByCustomer),
                idempotency_key: Some("example-refund-order-42-part-1".to_owned()),
                ..RefundRequest::default()
            })
            .await?;
        tracing::info!(refund_id = %refund.id, status = ?refund.status, "created refund");
    }

    Ok(())
}
