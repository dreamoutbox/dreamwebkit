#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use dreamwebkit_stripe::{
    CheckoutSessionRequest, DEFAULT_CURRENCY, RefundReason, RefundRequest, StripeError,
    StripeService,
};
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn create_checkout_session_encodes_form_and_parses_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/checkout/sessions"))
        .and(header("authorization", "Bearer sk_test_123"))
        .and(header("idempotency-key", "checkout-order-42"))
        .and(body_string_contains("mode=payment"))
        .and(body_string_contains("client_reference_id=42"))
        .and(body_string_contains("customer_email=buyer%40example.com"))
        .and(body_string_contains(
            "line_items%5B0%5D%5Bprice_data%5D%5Bcurrency%5D=usd",
        ))
        .and(body_string_contains(
            "line_items%5B0%5D%5Bprice_data%5D%5Bproduct_data%5D%5Bname%5D=Pro+Plan",
        ))
        .and(body_string_contains(
            "line_items%5B0%5D%5Bprice_data%5D%5Bunit_amount%5D=1500",
        ))
        .and(body_string_contains("metadata%5Border_id%5D=42"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "cs_test_abc123",
            "url": "https://checkout.stripe.com/c/pay/cs_test_abc123",
            "status": "open",
            "payment_status": "unpaid"
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let mut metadata = BTreeMap::new();
    metadata.insert("order_id".to_owned(), "42".to_owned());

    let cs = svc
        .create_checkout_session(&CheckoutSessionRequest {
            client_reference_id: Some("42".to_owned()),
            currency: DEFAULT_CURRENCY.to_owned(),
            customer_email: Some("buyer@example.com".to_owned()),
            product_name: "Pro Plan".to_owned(),
            description: Some("Monthly access".to_owned()),
            amount_cents: 1500,
            quantity: 1,
            success_url: "https://app.example.com/success".to_owned(),
            cancel_url: "https://app.example.com/cancel".to_owned(),
            metadata,
            idempotency_key: Some("checkout-order-42".to_owned()),
        })
        .await
        .expect("create checkout session");

    assert_eq!(cs.id, "cs_test_abc123");
    assert_eq!(
        cs.url.as_deref(),
        Some("https://checkout.stripe.com/c/pay/cs_test_abc123")
    );
}

#[tokio::test]
async fn refund_sends_idempotency_key_and_maps_payment_intent_or_charge() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/refunds"))
        .and(header("authorization", "Bearer sk_test_123"))
        .and(header("idempotency-key", "refund-order-42-part-1"))
        .and(body_string_contains("payment_intent=pi_123"))
        .and(body_string_contains("amount=500"))
        .and(body_string_contains("reason=requested_by_customer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "re_test_999",
            "amount": 500,
            "currency": "usd",
            "status": "succeeded",
            "payment_intent": "pi_123",
            "reason": "requested_by_customer"
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let refund = svc
        .refund(&RefundRequest {
            payment_id: "pi_123".to_owned(),
            amount_cents: Some(500),
            reason: Some(RefundReason::RequestedByCustomer),
            idempotency_key: Some("refund-order-42-part-1".to_owned()),
            metadata: BTreeMap::new(),
        })
        .await
        .expect("issue refund");

    assert_eq!(refund.id, "re_test_999");
    assert_eq!(refund.amount, 500);
    assert_eq!(refund.status.as_deref(), Some("succeeded"));
}

#[tokio::test]
async fn maps_stripe_api_error_payload() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/refunds"))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
            "error": {
                "type": "invalid_request_error",
                "code": "charge_already_refunded",
                "message": "Charge ch_123 has already been refunded."
            }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let err = svc
        .refund(&RefundRequest {
            payment_id: "ch_123".to_owned(),
            ..RefundRequest::default()
        })
        .await
        .expect_err("stripe 400 must fail");

    match err {
        StripeError::Api {
            status,
            error_type,
            code,
            message,
        } => {
            assert_eq!(status, 400);
            assert_eq!(error_type.as_deref(), Some("invalid_request_error"));
            assert_eq!(code.as_deref(), Some("charge_already_refunded"));
            assert!(message.contains("already been refunded"));
        }
        other => panic!("expected StripeError::Api, got {other:?}"),
    }
}
