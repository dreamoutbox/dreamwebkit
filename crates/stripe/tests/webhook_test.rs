#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use chrono::Utc;
use dreamwebkit_stripe::{
    EventType, StripeError, StripeService, WebhookEvent, sign_webhook_payload,
};

const TEST_SECRET: &str = "whsec_test_signing_secret_123";

fn checkout_completed_payload() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "id": "evt_checkout_1",
        "type": "checkout.session.completed",
        "data": {
            "object": {
                "id": "cs_test_999",
                "object": "checkout.session",
                "client_reference_id": "42",
                "payment_intent": "pi_test_777",
                "customer": "cus_test_111",
                "payment_status": "paid",
                "amount_total": 1500,
                "currency": "usd",
                "metadata": {
                    "order_id": "42"
                }
            }
        }
    }))
    .expect("serialize checkout fixture")
}

fn charge_refunded_payload() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "id": "evt_refund_1",
        "type": "charge.refunded",
        "data": {
            "object": {
                "id": "ch_test_555",
                "object": "charge",
                "payment_intent": "pi_test_777",
                "status": "succeeded",
                "amount_refunded": 500,
                "currency": "usd",
                "metadata": {}
            }
        }
    }))
    .expect("serialize refund fixture")
}

#[tokio::test]
async fn verifies_and_dispatches_checkout_and_refund_events() {
    let svc = StripeService::new("sk_test_dummy").expect("create service");
    let seen: Arc<Mutex<Vec<WebhookEvent>>> = Arc::new(Mutex::new(Vec::new()));

    let seen_checkout = seen.clone();
    svc.on_event(EventType::CheckoutSessionCompleted, move |evt| {
        let bucket = seen_checkout.clone();
        async move {
            bucket.lock().expect("lock").push(evt);
            Ok::<(), String>(())
        }
    });

    let seen_refund = seen.clone();
    svc.on_event(EventType::ChargeRefunded, move |evt| {
        let bucket = seen_refund.clone();
        async move {
            bucket.lock().expect("lock").push(evt);
            Ok::<(), String>(())
        }
    });

    let now = Utc::now().timestamp();
    let checkout_body = checkout_completed_payload();
    let checkout_sig =
        sign_webhook_payload(TEST_SECRET, now, &checkout_body).expect("sign checkout");
    svc.handle_webhook(TEST_SECRET, &checkout_sig, &checkout_body)
        .await
        .expect("dispatch checkout event");

    let refund_body = charge_refunded_payload();
    let refund_sig = sign_webhook_payload(TEST_SECRET, now, &refund_body).expect("sign refund");
    svc.handle_webhook(TEST_SECRET, &refund_sig, &refund_body)
        .await
        .expect("dispatch refund event");

    let events = seen.lock().expect("lock");
    assert_eq!(events.len(), 2);

    assert_eq!(events[0].event_type, EventType::CheckoutSessionCompleted);
    assert_eq!(events[0].session_id.as_deref(), Some("cs_test_999"));
    assert_eq!(events[0].payment_id.as_deref(), Some("pi_test_777"));
    assert_eq!(
        events[0].metadata.get("order_id").map(String::as_str),
        Some("42")
    );

    assert_eq!(events[1].event_type, EventType::ChargeRefunded);
    assert_eq!(events[1].payment_id.as_deref(), Some("pi_test_777"));
    assert_eq!(events[1].amount_cents, Some(500));
    assert_eq!(events[1].status.as_deref(), Some("succeeded"));
}

#[tokio::test]
async fn rejects_invalid_and_stale_signatures() {
    let svc = StripeService::new("sk_test_dummy").expect("create service");
    let body = checkout_completed_payload();
    let now = Utc::now().timestamp();

    let wrong_secret_sig = sign_webhook_payload("whsec_wrong", now, &body).expect("sign wrong");
    let err = svc
        .handle_webhook(TEST_SECRET, &wrong_secret_sig, &body)
        .await
        .expect_err("wrong secret must fail");
    assert!(matches!(err, StripeError::InvalidSignature(_)));

    let stale_ts = now - 600;
    let stale_sig = sign_webhook_payload(TEST_SECRET, stale_ts, &body).expect("sign stale");
    let stale_err = svc
        .handle_webhook(TEST_SECRET, &stale_sig, &body)
        .await
        .expect_err("stale signature must fail");
    assert!(matches!(stale_err, StripeError::InvalidSignature(_)));
}

#[cfg(feature = "axum")]
#[tokio::test]
async fn axum_webhook_handler_returns_200_400_and_500_correctly() {
    use axum::Router;
    use axum::body::Body;
    use axum::routing::post;
    use dreamwebkit_stripe::axum::{WebhookState, stripe_webhook_handler};
    use http::{Request, StatusCode};
    use tower::ServiceExt;

    let svc = StripeService::new("sk_test_dummy").expect("create service");
    svc.on_event(EventType::CheckoutSessionCompleted, |_evt| async move {
        Ok::<(), String>(())
    });
    svc.on_event(EventType::ChargeRefunded, |_evt| async move {
        Err::<(), String>("database unavailable".to_owned())
    });

    let state = WebhookState::from_service(TEST_SECRET, &svc);
    let build_app = || {
        Router::new()
            .route("/webhooks/stripe", post(stripe_webhook_handler))
            .with_state(state.clone())
    };

    let now = Utc::now().timestamp();

    // 1. Valid checkout event -> 200 OK
    let checkout_body = checkout_completed_payload();
    let sig = sign_webhook_payload(TEST_SECRET, now, &checkout_body).expect("sign");
    let ok_resp = build_app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/stripe")
                .header("stripe-signature", sig)
                .body(Body::from(checkout_body.clone()))
                .expect("build req"),
        )
        .await
        .expect("call app");
    assert_eq!(ok_resp.status(), StatusCode::OK);

    // 2. Bad signature -> 400 Bad Request
    let bad_sig_resp = build_app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/stripe")
                .header("stripe-signature", format!("t={now},v1=deadbeef"))
                .body(Body::from(checkout_body))
                .expect("build req"),
        )
        .await
        .expect("call app");
    assert_eq!(bad_sig_resp.status(), StatusCode::BAD_REQUEST);

    // 3. Handler error -> 500 Internal Server Error so Stripe retries
    let refund_body = charge_refunded_payload();
    let refund_sig = sign_webhook_payload(TEST_SECRET, now, &refund_body).expect("sign");
    let retry_resp = build_app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhooks/stripe")
                .header("stripe-signature", refund_sig)
                .body(Body::from(refund_body))
                .expect("build req"),
        )
        .await
        .expect("call app");
    assert_eq!(retry_resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
}
