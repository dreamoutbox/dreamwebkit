#![cfg(feature = "subscription")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::env;

use dreamwebkit_stripe::subscription::{
    CancelMode, ChangePlanRequest, CustomerPortalRequest, PgSubscriptionRepository,
    SubscriptionCheckoutRequest, SubscriptionRepository, SubscriptionService, SubscriptionStatus,
    migrate, sync_webhook_event,
};
use dreamwebkit_stripe::{StripeService, WebhookEvent};
use dreamwebkit_user::{PgUserRepository, UserService};
use sqlx::Executor;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const DEFAULT_DATABASE_URL: &str = "postgres://dream:dream@localhost:5432/dream";

#[tokio::test]
async fn subscription_api_checkout_portal_cancel_and_change_plan() {
    let server = MockServer::start().await;

    // 1. Checkout session in subscription mode
    Mock::given(method("POST"))
        .and(path("/v1/checkout/sessions"))
        .and(header("authorization", "Bearer sk_test_sub"))
        .and(body_string_contains("mode=subscription"))
        .and(body_string_contains(
            "line_items%5B0%5D%5Bprice%5D=price_pro",
        ))
        .and(body_string_contains("line_items%5B0%5D%5Bquantity%5D=2"))
        .and(body_string_contains(
            "subscription_data%5Btrial_period_days%5D=14",
        ))
        .and(body_string_contains(
            "subscription_data%5Bmetadata%5D%5Buser_id%5D=7",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "cs_sub_1",
            "url": "https://checkout.stripe.com/c/pay/cs_sub_1",
            "status": "open"
        })))
        .mount(&server)
        .await;

    // 2. Customer portal session
    Mock::given(method("POST"))
        .and(path("/v1/billing_portal/sessions"))
        .and(body_string_contains("customer=cus_123"))
        .and(body_string_contains(
            "return_url=https%3A%2F%2Fapp.example.com%2Fbilling",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "bps_1",
            "url": "https://billing.stripe.com/session/bps_1"
        })))
        .mount(&server)
        .await;

    // 3. Get subscription (used directly and by change_plan)
    Mock::given(method("GET"))
        .and(path("/v1/subscriptions/sub_123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "sub_123",
            "customer": "cus_123",
            "status": "active",
            "cancel_at_period_end": false,
            "current_period_end": 1_800_000_000,
            "items": {
                "data": [{
                    "id": "si_item_1",
                    "price": { "id": "price_pro" }
                }]
            }
        })))
        .mount(&server)
        .await;

    // 4. Change plan (POST /v1/subscriptions/sub_123 with items[0][price]=price_enterprise)
    Mock::given(method("POST"))
        .and(path("/v1/subscriptions/sub_123"))
        .and(body_string_contains("items%5B0%5D%5Bid%5D=si_item_1"))
        .and(body_string_contains(
            "items%5B0%5D%5Bprice%5D=price_enterprise",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "sub_123",
            "customer": "cus_123",
            "status": "active",
            "cancel_at_period_end": false,
            "current_period_end": 1_800_000_000,
            "items": {
                "data": [{
                    "id": "si_item_1",
                    "price": { "id": "price_enterprise" }
                }]
            }
        })))
        .mount(&server)
        .await;

    // 5. Cancel at period end
    Mock::given(method("POST"))
        .and(path("/v1/subscriptions/sub_123"))
        .and(body_string_contains("cancel_at_period_end=true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "sub_123",
            "customer": "cus_123",
            "status": "active",
            "cancel_at_period_end": true,
            "current_period_end": 1_800_000_000
        })))
        .mount(&server)
        .await;

    // 6. Immediate cancel
    Mock::given(method("DELETE"))
        .and(path("/v1/subscriptions/sub_123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "sub_123",
            "customer": "cus_123",
            "status": "canceled",
            "cancel_at_period_end": false
        })))
        .mount(&server)
        .await;

    let stripe = StripeService::with_base_url("sk_test_sub", server.uri()).expect("stripe");
    let subs = SubscriptionService::new(stripe);

    let mut metadata = BTreeMap::new();
    metadata.insert("user_id".to_owned(), "7".to_owned());

    let cs = subs
        .create_checkout_session(&SubscriptionCheckoutRequest {
            client_reference_id: Some("7".to_owned()),
            customer_email: Some("buyer@example.com".to_owned()),
            price_id: "price_pro".to_owned(),
            quantity: 2,
            trial_period_days: Some(14),
            success_url: "https://app.example.com/ok".to_owned(),
            cancel_url: "https://app.example.com/cancel".to_owned(),
            metadata,
            ..SubscriptionCheckoutRequest::default()
        })
        .await
        .expect("create sub checkout");
    assert_eq!(cs.id, "cs_sub_1");

    let portal = subs
        .create_customer_portal_session(&CustomerPortalRequest {
            customer_id: "cus_123".to_owned(),
            return_url: "https://app.example.com/billing".to_owned(),
        })
        .await
        .expect("create portal session");
    assert_eq!(portal.id, "bps_1");

    let fetched = subs
        .get_subscription("sub_123")
        .await
        .expect("get subscription");
    assert_eq!(fetched.first_price_id(), Some("price_pro"));

    let upgraded = subs
        .change_plan(&ChangePlanRequest {
            subscription_id: "sub_123".to_owned(),
            new_price_id: "price_enterprise".to_owned(),
            quantity: None,
            proration_behavior: None,
        })
        .await
        .expect("change plan");
    assert_eq!(upgraded.first_price_id(), Some("price_enterprise"));

    let scheduled_cancel = subs
        .cancel_subscription("sub_123", CancelMode::AtPeriodEnd)
        .await
        .expect("cancel at period end");
    assert!(scheduled_cancel.cancel_at_period_end);

    let immediate_cancel = subs
        .cancel_subscription("sub_123", CancelMode::Immediate)
        .await
        .expect("cancel immediately");
    assert_eq!(immediate_cancel.status, SubscriptionStatus::Canceled);
}

#[tokio::test]
async fn postgres_subscription_migration_and_webhook_sync() {
    let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .expect("connect postgres");

    let schema = format!("test_sub_{}", Uuid::new_v4().simple());
    admin
        .execute(format!("CREATE SCHEMA {schema}").as_str())
        .await
        .expect("create schema");

    let schema_for_hook = schema.clone();
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .after_connect(move |conn, _meta| {
            let s = schema_for_hook.clone();
            Box::pin(async move {
                conn.execute(format!("SET search_path TO {s}").as_str())
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .expect("connect schema pool");

    // Users table must exist before subscriptions FK migration.
    dreamwebkit_user::migrate(&pool)
        .await
        .expect("migrate user module");
    let sub_report = migrate(&pool).await.expect("migrate subscription module");
    assert_eq!(sub_report.applied, vec![1]);

    let user_svc = UserService::new(PgUserRepository::new(pool.clone()));
    let user = user_svc
        .register("subscriber@example.com", "strong-pass-123")
        .await
        .expect("register user");

    let repo = PgSubscriptionRepository::new(pool.clone());

    // 1. customer.subscription.created
    let created_payload = serde_json::to_vec(&serde_json::json!({
        "id": "evt_sub_created",
        "type": "customer.subscription.created",
        "data": {
            "object": {
                "id": "sub_pg_1",
                "object": "subscription",
                "customer": "cus_pg_1",
                "status": "trialing",
                "cancel_at_period_end": false,
                "current_period_end": 1_800_000_000,
                "metadata": { "user_id": user.id.to_string() },
                "items": {
                    "data": [{
                        "id": "si_1",
                        "price": { "id": "price_starter" }
                    }]
                }
            }
        }
    }))
    .expect("serialize created");
    let created_evt = WebhookEvent::from_stripe_json(&created_payload).expect("parse created");
    let record = sync_webhook_event(&repo, &created_evt, None)
        .await
        .expect("sync created")
        .expect("record saved");
    assert_eq!(record.user_id, user.id);
    assert_eq!(record.status, SubscriptionStatus::Trialing);
    assert_eq!(record.stripe_price_id.as_deref(), Some("price_starter"));

    // 2. invoice.payment_failed -> past_due
    let failed_payload = serde_json::to_vec(&serde_json::json!({
        "id": "evt_inv_fail",
        "type": "invoice.payment_failed",
        "data": {
            "object": {
                "id": "in_1",
                "object": "invoice",
                "subscription": "sub_pg_1",
                "customer": "cus_pg_1",
                "status": "open"
            }
        }
    }))
    .expect("serialize invoice failed");
    let failed_evt = WebhookEvent::from_stripe_json(&failed_payload).expect("parse failed");
    let updated = sync_webhook_event(&repo, &failed_evt, None)
        .await
        .expect("sync failed")
        .expect("record updated");
    assert_eq!(updated.status, SubscriptionStatus::PastDue);

    // 3. invoice.paid -> active
    let paid_payload = serde_json::to_vec(&serde_json::json!({
        "id": "evt_inv_paid",
        "type": "invoice.paid",
        "data": {
            "object": {
                "id": "in_2",
                "object": "invoice",
                "subscription": "sub_pg_1",
                "customer": "cus_pg_1",
                "status": "paid"
            }
        }
    }))
    .expect("serialize invoice paid");
    let paid_evt = WebhookEvent::from_stripe_json(&paid_payload).expect("parse paid");
    let active = sync_webhook_event(&repo, &paid_evt, None)
        .await
        .expect("sync paid")
        .expect("record updated");
    assert_eq!(active.status, SubscriptionStatus::Active);

    // 4. customer.subscription.deleted -> canceled (resolves user_id from existing DB row!)
    let deleted_payload = serde_json::to_vec(&serde_json::json!({
        "id": "evt_sub_del",
        "type": "customer.subscription.deleted",
        "data": {
            "object": {
                "id": "sub_pg_1",
                "object": "subscription",
                "customer": "cus_pg_1",
                "status": "canceled",
                "cancel_at_period_end": false
            }
        }
    }))
    .expect("serialize deleted");
    let deleted_evt = WebhookEvent::from_stripe_json(&deleted_payload).expect("parse deleted");
    let canceled = sync_webhook_event(&repo, &deleted_evt, None)
        .await
        .expect("sync deleted")
        .expect("record updated");
    assert_eq!(canceled.status, SubscriptionStatus::Canceled);

    let all_for_user = repo
        .find_by_user_id(user.id)
        .await
        .expect("find_by_user_id");
    assert_eq!(all_for_user.len(), 1);
    assert_eq!(all_for_user[0].stripe_subscription_id, "sub_pg_1");

    pool.close().await;
    admin
        .execute(format!("DROP SCHEMA IF EXISTS {schema} CASCADE").as_str())
        .await
        .expect("drop schema");
    admin.close().await;
}
