#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use dreamwebkit_stripe::{
    BillingInterval, CreatePriceRequest, DEFAULT_CURRENCY, ListPricesRequest, PriceRecurring,
    StripeError, StripeService, UpdatePriceRequest,
};
use wiremock::matchers::{body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn create_price_recurring_encodes_form_and_parses_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/prices"))
        .and(header("authorization", "Bearer sk_test_123"))
        .and(header("idempotency-key", "price-pro-quarterly"))
        .and(body_string_contains("product=prod_123"))
        .and(body_string_contains("currency=usd"))
        .and(body_string_contains("unit_amount=4900"))
        .and(body_string_contains("recurring%5Binterval%5D=month"))
        .and(body_string_contains("recurring%5Binterval_count%5D=3"))
        .and(body_string_contains("nickname=Pro+Quarterly"))
        .and(body_string_contains("lookup_key=pro_quarterly"))
        .and(body_string_contains("active=true"))
        .and(body_string_contains("metadata%5Bplan%5D=pro"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "price_123",
            "product": "prod_123",
            "currency": "usd",
            "unit_amount": 4900,
            "active": true,
            "nickname": "Pro Quarterly",
            "lookup_key": "pro_quarterly",
            "recurring": {
                "interval": "month",
                "interval_count": 3
            },
            "metadata": { "plan": "pro" }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let mut metadata = BTreeMap::new();
    metadata.insert("plan".to_owned(), "pro".to_owned());

    let price = svc
        .create_price(&CreatePriceRequest {
            product_id: "prod_123".to_owned(),
            currency: " USD ".to_owned(),
            unit_amount_cents: 4900,
            recurring: Some(PriceRecurring {
                interval: BillingInterval::Month,
                interval_count: Some(3),
            }),
            nickname: Some("Pro Quarterly".to_owned()),
            lookup_key: Some("pro_quarterly".to_owned()),
            active: Some(true),
            metadata,
            idempotency_key: Some("price-pro-quarterly".to_owned()),
        })
        .await
        .expect("create recurring price");

    assert_eq!(price.id, "price_123");
    assert_eq!(price.product, "prod_123");
    assert_eq!(price.currency, "usd");
    assert_eq!(price.unit_amount, Some(4900));
    assert!(price.active);
    assert_eq!(price.nickname.as_deref(), Some("Pro Quarterly"));
    assert_eq!(price.lookup_key.as_deref(), Some("pro_quarterly"));
    assert_eq!(
        price.recurring,
        Some(PriceRecurring {
            interval: BillingInterval::Month,
            interval_count: Some(3),
        })
    );
}

#[tokio::test]
async fn create_price_one_time_allows_zero_amount_and_omits_recurring() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/prices"))
        .and(body_string_contains("product=prod_free"))
        .and(body_string_contains("currency=usd"))
        .and(body_string_contains("unit_amount=0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "price_free",
            "product": "prod_free",
            "currency": "usd",
            "unit_amount": 0,
            "active": true,
            "nickname": null,
            "lookup_key": null,
            "recurring": null,
            "metadata": {}
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let price = svc
        .create_price(&CreatePriceRequest {
            product_id: "prod_free".to_owned(),
            currency: DEFAULT_CURRENCY.to_owned(),
            unit_amount_cents: 0,
            ..CreatePriceRequest::default()
        })
        .await
        .expect("create zero one-time price");

    assert_eq!(price.id, "price_free");
    assert_eq!(price.unit_amount, Some(0));
    assert!(price.recurring.is_none());

    let requests = server.received_requests().await.expect("received requests");
    assert_eq!(requests.len(), 1);
    let body = String::from_utf8_lossy(&requests[0].body);
    assert!(
        !body.contains("recurring"),
        "one-time price must omit recurring params, got: {body}"
    );
}

#[tokio::test]
async fn get_price_fetches_by_id() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/prices/price_123"))
        .and(header("authorization", "Bearer sk_test_123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "price_123",
            "product": "prod_123",
            "currency": "usd",
            "unit_amount": 1900,
            "active": true,
            "nickname": null,
            "lookup_key": null,
            "recurring": { "interval": "month", "interval_count": 1 },
            "metadata": {}
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let price = svc.get_price("price_123").await.expect("get price");

    assert_eq!(price.id, "price_123");
    assert_eq!(
        price.recurring,
        Some(PriceRecurring {
            interval: BillingInterval::Month,
            interval_count: Some(1),
        })
    );
}

#[tokio::test]
async fn list_prices_sends_filters_and_parses_page() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/prices"))
        .and(header("authorization", "Bearer sk_test_123"))
        .and(query_param("product", "prod_123"))
        .and(query_param("active", "true"))
        .and(query_param("lookup_keys[0]", "pro_monthly"))
        .and(query_param("limit", "25"))
        .and(query_param("starting_after", "price_0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [
                {
                    "id": "price_1",
                    "product": "prod_123",
                    "currency": "usd",
                    "unit_amount": 1900,
                    "active": true,
                    "nickname": "Pro Monthly",
                    "lookup_key": "pro_monthly",
                    "recurring": { "interval": "month", "interval_count": 1 },
                    "metadata": {}
                }
            ],
            "has_more": false
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let page = svc
        .list_prices(&ListPricesRequest {
            product_id: Some("prod_123".to_owned()),
            active: Some(true),
            lookup_key: Some("pro_monthly".to_owned()),
            limit: Some(25),
            starting_after: Some("price_0".to_owned()),
        })
        .await
        .expect("list prices");

    assert_eq!(page.len(), 1);
    assert!(!page.has_more);
    assert_eq!(page.data[0].id, "price_1");
}

#[tokio::test]
async fn update_price_and_archive_price() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/prices/price_123"))
        .and(header("idempotency-key", "price-update-1"))
        .and(body_string_contains("nickname=Pro+V2"))
        .and(body_string_contains("lookup_key=pro_v2"))
        .and(body_string_contains("metadata%5Btier%5D=v2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "price_123",
            "product": "prod_123",
            "currency": "usd",
            "unit_amount": 1900,
            "active": true,
            "nickname": "Pro V2",
            "lookup_key": "pro_v2",
            "recurring": { "interval": "month", "interval_count": 1 },
            "metadata": { "tier": "v2" }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let mut metadata = BTreeMap::new();
    metadata.insert("tier".to_owned(), "v2".to_owned());

    let updated = svc
        .update_price(
            "price_123",
            &UpdatePriceRequest {
                nickname: Some("Pro V2".to_owned()),
                lookup_key: Some("pro_v2".to_owned()),
                metadata,
                idempotency_key: Some("price-update-1".to_owned()),
                ..UpdatePriceRequest::default()
            },
        )
        .await
        .expect("update price");
    assert_eq!(updated.nickname.as_deref(), Some("Pro V2"));

    let archive_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/prices/price_123"))
        .and(body_string_contains("active=false"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "price_123",
            "product": "prod_123",
            "currency": "usd",
            "unit_amount": 1900,
            "active": false,
            "nickname": "Pro V2",
            "lookup_key": "pro_v2",
            "recurring": { "interval": "month", "interval_count": 1 },
            "metadata": {}
        })))
        .mount(&archive_server)
        .await;

    let archive_svc =
        StripeService::with_base_url("sk_test_123", archive_server.uri()).expect("create service");
    let archived = archive_svc
        .archive_price("price_123")
        .await
        .expect("archive price");
    assert!(!archived.active);
}

#[tokio::test]
async fn rejects_invalid_price_requests() {
    let svc =
        StripeService::with_base_url("sk_test_123", "http://127.0.0.1:9").expect("create service");

    let empty_product = svc
        .create_price(&CreatePriceRequest {
            product_id: "  ".to_owned(),
            unit_amount_cents: 1000,
            ..CreatePriceRequest::default()
        })
        .await
        .expect_err("empty product_id must fail");
    assert!(matches!(empty_product, StripeError::InvalidRequest(_)));

    let negative_amount = svc
        .create_price(&CreatePriceRequest {
            product_id: "prod_123".to_owned(),
            unit_amount_cents: -1,
            ..CreatePriceRequest::default()
        })
        .await
        .expect_err("negative unit_amount_cents must fail");
    assert!(matches!(negative_amount, StripeError::InvalidRequest(_)));

    let zero_interval_count = svc
        .create_price(&CreatePriceRequest {
            product_id: "prod_123".to_owned(),
            unit_amount_cents: 1000,
            recurring: Some(PriceRecurring {
                interval: BillingInterval::Year,
                interval_count: Some(0),
            }),
            ..CreatePriceRequest::default()
        })
        .await
        .expect_err("zero interval_count must fail");
    assert!(matches!(
        zero_interval_count,
        StripeError::InvalidRequest(_)
    ));

    let empty_get = svc.get_price("").await.expect_err("empty id must fail");
    assert!(matches!(empty_get, StripeError::InvalidRequest(_)));

    let empty_update = svc
        .update_price("  ", &UpdatePriceRequest::default())
        .await
        .expect_err("empty id must fail");
    assert!(matches!(empty_update, StripeError::InvalidRequest(_)));

    let empty_archive = svc.archive_price("").await.expect_err("empty id must fail");
    assert!(matches!(empty_archive, StripeError::InvalidRequest(_)));

    let zero_limit = svc
        .list_prices(&ListPricesRequest {
            limit: Some(0),
            ..ListPricesRequest::default()
        })
        .await
        .expect_err("limit 0 must fail");
    assert!(matches!(zero_limit, StripeError::InvalidRequest(_)));

    let over_limit = svc
        .list_prices(&ListPricesRequest {
            limit: Some(101),
            ..ListPricesRequest::default()
        })
        .await
        .expect_err("limit 101 must fail");
    assert!(matches!(over_limit, StripeError::InvalidRequest(_)));
}

#[tokio::test]
async fn maps_stripe_api_error_for_price() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/prices"))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
            "error": {
                "type": "invalid_request_error",
                "code": "resource_missing",
                "message": "No such product: 'prod_bad'"
            }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let err = svc
        .create_price(&CreatePriceRequest {
            product_id: "prod_bad".to_owned(),
            unit_amount_cents: 1000,
            ..CreatePriceRequest::default()
        })
        .await
        .expect_err("400 must map to StripeError::Api");

    match err {
        StripeError::Api {
            status,
            error_type,
            code,
            message,
        } => {
            assert_eq!(status, 400);
            assert_eq!(error_type.as_deref(), Some("invalid_request_error"));
            assert_eq!(code.as_deref(), Some("resource_missing"));
            assert!(message.contains("prod_bad"));
        }
        other => panic!("expected StripeError::Api, got {other:?}"),
    }
}
