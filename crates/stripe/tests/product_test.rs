#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use dreamwebkit_stripe::{
    CreateProductRequest, ListProductsRequest, StripeError, StripeService, UpdateProductRequest,
};
use wiremock::matchers::{body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn create_product_encodes_form_and_parses_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/products"))
        .and(header("authorization", "Bearer sk_test_123"))
        .and(header("idempotency-key", "prod-create-pro"))
        .and(body_string_contains("name=Pro+Plan"))
        .and(body_string_contains("description=Full+access"))
        .and(body_string_contains("active=true"))
        .and(body_string_contains("metadata%5Btier%5D=pro"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "prod_123",
            "name": "Pro Plan",
            "description": "Full access",
            "active": true,
            "metadata": { "tier": "pro" }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let mut metadata = BTreeMap::new();
    metadata.insert("tier".to_owned(), "pro".to_owned());

    let product = svc
        .create_product(&CreateProductRequest {
            name: "Pro Plan".to_owned(),
            description: Some("Full access".to_owned()),
            active: Some(true),
            metadata,
            idempotency_key: Some("prod-create-pro".to_owned()),
        })
        .await
        .expect("create product");

    assert_eq!(product.id, "prod_123");
    assert_eq!(product.name, "Pro Plan");
    assert_eq!(product.description.as_deref(), Some("Full access"));
    assert!(product.active);
    assert_eq!(
        product.metadata.get("tier").map(String::as_str),
        Some("pro")
    );
}

#[tokio::test]
async fn get_product_fetches_by_id() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/products/prod_123"))
        .and(header("authorization", "Bearer sk_test_123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "prod_123",
            "name": "Pro Plan",
            "description": null,
            "active": true,
            "metadata": {}
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let product = svc.get_product("prod_123").await.expect("get product");

    assert_eq!(product.id, "prod_123");
    assert_eq!(product.name, "Pro Plan");
    assert!(product.description.is_none());
    assert!(product.active);
}

#[tokio::test]
async fn list_products_sends_query_params_and_parses_page() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/products"))
        .and(header("authorization", "Bearer sk_test_123"))
        .and(query_param("active", "true"))
        .and(query_param("limit", "10"))
        .and(query_param("starting_after", "prod_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": [
                {
                    "id": "prod_2",
                    "name": "Starter",
                    "description": null,
                    "active": true,
                    "metadata": {}
                }
            ],
            "has_more": true
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let page = svc
        .list_products(&ListProductsRequest {
            active: Some(true),
            limit: Some(10),
            starting_after: Some("prod_1".to_owned()),
        })
        .await
        .expect("list products");

    assert_eq!(page.len(), 1);
    assert!(!page.is_empty());
    assert!(page.has_more);
    assert_eq!(page.data[0].id, "prod_2");
}

#[tokio::test]
async fn update_product_and_archive_product() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/products/prod_123"))
        .and(header("idempotency-key", "prod-update-1"))
        .and(body_string_contains("name=Pro+Plus"))
        .and(body_string_contains("metadata%5Btier%5D=plus"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "prod_123",
            "name": "Pro Plus",
            "description": null,
            "active": true,
            "metadata": { "tier": "plus" }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let mut metadata = BTreeMap::new();
    metadata.insert("tier".to_owned(), "plus".to_owned());

    let updated = svc
        .update_product(
            "prod_123",
            &UpdateProductRequest {
                name: Some("Pro Plus".to_owned()),
                metadata,
                idempotency_key: Some("prod-update-1".to_owned()),
                ..UpdateProductRequest::default()
            },
        )
        .await
        .expect("update product");
    assert_eq!(updated.name, "Pro Plus");

    let archive_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/products/prod_123"))
        .and(body_string_contains("active=false"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "prod_123",
            "name": "Pro Plus",
            "description": null,
            "active": false,
            "metadata": {}
        })))
        .mount(&archive_server)
        .await;

    let archive_svc =
        StripeService::with_base_url("sk_test_123", archive_server.uri()).expect("create service");
    let archived = archive_svc
        .archive_product("prod_123")
        .await
        .expect("archive product");
    assert!(!archived.active);
}

#[tokio::test]
async fn rejects_invalid_product_requests() {
    let svc =
        StripeService::with_base_url("sk_test_123", "http://127.0.0.1:9").expect("create service");

    let empty_name = svc
        .create_product(&CreateProductRequest {
            name: "   ".to_owned(),
            ..CreateProductRequest::default()
        })
        .await
        .expect_err("empty name must fail");
    assert!(matches!(empty_name, StripeError::InvalidRequest(_)));

    let empty_get = svc.get_product("  ").await.expect_err("empty id must fail");
    assert!(matches!(empty_get, StripeError::InvalidRequest(_)));

    let empty_update_id = svc
        .update_product("", &UpdateProductRequest::default())
        .await
        .expect_err("empty id must fail");
    assert!(matches!(empty_update_id, StripeError::InvalidRequest(_)));

    let empty_update_name = svc
        .update_product(
            "prod_123",
            &UpdateProductRequest {
                name: Some(String::new()),
                ..UpdateProductRequest::default()
            },
        )
        .await
        .expect_err("empty update name must fail");
    assert!(matches!(empty_update_name, StripeError::InvalidRequest(_)));

    let empty_archive = svc
        .archive_product("")
        .await
        .expect_err("empty id must fail");
    assert!(matches!(empty_archive, StripeError::InvalidRequest(_)));

    let zero_limit = svc
        .list_products(&ListProductsRequest {
            limit: Some(0),
            ..ListProductsRequest::default()
        })
        .await
        .expect_err("limit 0 must fail");
    assert!(matches!(zero_limit, StripeError::InvalidRequest(_)));

    let over_limit = svc
        .list_products(&ListProductsRequest {
            limit: Some(101),
            ..ListProductsRequest::default()
        })
        .await
        .expect_err("limit 101 must fail");
    assert!(matches!(over_limit, StripeError::InvalidRequest(_)));
}

#[tokio::test]
async fn maps_stripe_api_error_for_product() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/products/prod_missing"))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "error": {
                "type": "invalid_request_error",
                "code": "resource_missing",
                "message": "No such product: 'prod_missing'"
            }
        })))
        .mount(&server)
        .await;

    let svc = StripeService::with_base_url("sk_test_123", server.uri()).expect("create service");
    let err = svc
        .get_product("prod_missing")
        .await
        .expect_err("404 must map to StripeError::Api");

    match err {
        StripeError::Api {
            status,
            error_type,
            code,
            message,
        } => {
            assert_eq!(status, 404);
            assert_eq!(error_type.as_deref(), Some("invalid_request_error"));
            assert_eq!(code.as_deref(), Some("resource_missing"));
            assert!(message.contains("prod_missing"));
        }
        other => panic!("expected StripeError::Api, got {other:?}"),
    }
}
