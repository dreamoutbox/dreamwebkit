use std::env;
use std::net::SocketAddr;

use anyhow::Result;
use axum::Router;
use axum::routing::post;
use dreamwebkit::stripe::axum::{WebhookState, stripe_webhook_handler};
use dreamwebkit::stripe::{EventType, StripeService};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let api_key =
        env::var("STRIPE_SECRET_KEY").unwrap_or_else(|_| "sk_test_placeholder".to_owned());
    let webhook_secret =
        env::var("STRIPE_WEBHOOK_SECRET").unwrap_or_else(|_| "whsec_placeholder".to_owned());
    let bind_addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3002".to_owned())
        .parse()?;

    let svc = StripeService::new(api_key)?;

    svc.on_event(EventType::CheckoutSessionCompleted, |evt| async move {
        let order_id = evt.metadata.get("order_id").cloned();
        tracing::info!(
            event_id = %evt.id,
            session_id = ?evt.session_id,
            payment_id = ?evt.payment_id,
            ?order_id,
            "fulfilling completed checkout session"
        );
        Ok::<(), String>(())
    });

    svc.on_event(EventType::ChargeRefunded, |evt| async move {
        tracing::info!(
            event_id = %evt.id,
            payment_id = ?evt.payment_id,
            status = ?evt.status,
            amount_cents = ?evt.amount_cents,
            "syncing refunded charge"
        );
        Ok::<(), String>(())
    });

    let state = WebhookState::from_service(webhook_secret, &svc);
    let app = Router::new()
        .route("/webhooks/stripe", post(stripe_webhook_handler))
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "stripe_webhook example listening on POST /webhooks/stripe");
    axum::serve(listener, app).await?;
    Ok(())
}
