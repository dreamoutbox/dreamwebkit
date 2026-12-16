use std::collections::BTreeMap;
use std::env;

use anyhow::Result;
use dreamwebkit::stripe::subscription::{
    PgSubscriptionRepository, SubscriptionCheckoutRequest, SubscriptionRepository,
    SubscriptionService, sync_webhook_event,
};
use dreamwebkit::stripe::{
    BillingInterval, CreatePriceRequest, CreateProductRequest, DEFAULT_CURRENCY, PriceRecurring,
    StripeService, WebhookEvent,
};
use dreamwebkit::user::{PgUserRepository, UserService};
use dreamwebkit::{MigrationModule, migrate_all};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://dream:dream@localhost:5432/dream".to_owned());
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    migrate_all(
        &pool,
        &[MigrationModule::User, MigrationModule::Subscription],
    )
    .await?;

    let users = UserService::new(PgUserRepository::new(pool.clone()));
    let email = format!("sub-{}@example.com", Uuid::new_v4().simple());
    let user = users.register(&email, "strong-pass-123").await?;

    let mut synced_price_id = "price_pro".to_owned();

    // If STRIPE_SECRET_KEY is provided, create a Product + recurring Price and Checkout Session.
    if let Ok(api_key) = env::var("STRIPE_SECRET_KEY")
        && !api_key.trim().is_empty()
        && !api_key.starts_with("sk_test_replace")
    {
        let stripe = StripeService::new(api_key)?;
        let product = stripe
            .create_product(&CreateProductRequest {
                name: "Pro Plan".to_owned(),
                description: Some("Monthly Pro subscription".to_owned()),
                ..CreateProductRequest::default()
            })
            .await?;
        tracing::info!(product_id = %product.id, "created stripe product");

        let price = stripe
            .create_price(&CreatePriceRequest {
                product_id: product.id,
                currency: DEFAULT_CURRENCY.to_owned(),
                unit_amount_cents: 1900,
                recurring: Some(PriceRecurring::new(BillingInterval::Month)),
                nickname: Some("Pro Monthly".to_owned()),
                ..CreatePriceRequest::default()
            })
            .await?;
        tracing::info!(price_id = %price.id, "created stripe recurring price");

        synced_price_id = price.id.clone();

        let subs = SubscriptionService::new(stripe);
        let mut metadata = BTreeMap::new();
        metadata.insert("user_id".to_owned(), user.id.to_string());

        let cs = subs
            .create_checkout_session(&SubscriptionCheckoutRequest {
                client_reference_id: Some(user.id.to_string()),
                customer_email: Some(user.email.clone()),
                price_id: price.id,
                quantity: 1,
                trial_period_days: Some(14),
                success_url: "https://app.example.com/billing/success".to_owned(),
                cancel_url: "https://app.example.com/billing/cancel".to_owned(),
                metadata,
                ..SubscriptionCheckoutRequest::default()
            })
            .await?;
        tracing::info!(session_id = %cs.id, url = ?cs.url, "created subscription checkout");
    }

    // Demonstrate syncing a subscription webhook event into PostgreSQL.
    let sub_id = format!("sub_example_{}", Uuid::new_v4().simple());
    let raw_event = serde_json::to_vec(&json!({
        "id": "evt_example_sub",
        "type": "customer.subscription.created",
        "data": {
            "object": {
                "id": sub_id,
                "object": "subscription",
                "customer": "cus_example_1",
                "status": "active",
                "cancel_at_period_end": false,
                "current_period_end": 1_800_000_000,
                "metadata": { "user_id": user.id.to_string() },
                "items": { "data": [{ "id": "si_1", "price": { "id": synced_price_id } }] }
            }
        }
    }))?;

    let event = WebhookEvent::from_stripe_json(&raw_event)?;
    let repo = PgSubscriptionRepository::new(pool);
    sync_webhook_event(&repo, &event, None).await?;

    let records = repo.find_by_user_id(user.id).await?;
    tracing::info!(
        user_id = user.id,
        count = records.len(),
        "synced subscription rows"
    );
    Ok(())
}
