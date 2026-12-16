#![cfg(feature = "axum")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::routing::get;
use axum::{Json, Router, middleware};
use chrono::Utc;
use dreamwebkit_user::axum::{AuthUser, jwt_auth_middleware};
use dreamwebkit_user::{JwtClaims, JwtConfig, JwtService, User};
use http::{Request, StatusCode, header};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use tower::ServiceExt;
use uuid::Uuid;

fn test_user() -> User {
    let now = Utc::now();
    User {
        id: 7,
        uuid: Uuid::new_v4(),
        email: "jwt-user@example.com".to_owned(),
        password_hash: "unused".to_owned(),
        created_at: now,
        updated_at: now,
    }
}

async fn protected_me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

fn build_app(jwt: JwtService) -> Router {
    Router::new()
        .route("/me", get(protected_me))
        .layer(middleware::from_fn_with_state(jwt, jwt_auth_middleware))
}

#[tokio::test]
async fn valid_bearer_token_authenticates_request() {
    let config = JwtConfig::new(
        "test-secret-key-at-least-32-bytes",
        "app",
        Duration::from_secs(600),
    );
    let jwt = JwtService::new(config);
    let user = test_user();
    let token = jwt.sign(&user).expect("sign jwt");

    let app = build_app(jwt);
    let req = Request::builder()
        .uri("/me")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .expect("build request");

    let resp = app.oneshot(req).await.expect("service call");
    assert_eq!(resp.status(), StatusCode::OK);

    let body = to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("read body");
    let extracted: AuthUser = serde_json::from_slice(&body).expect("deserialize AuthUser");
    assert_eq!(extracted.id, user.id);
    assert_eq!(extracted.uuid, user.uuid);
    assert_eq!(extracted.email, user.email);
}

#[tokio::test]
async fn rejects_missing_expired_and_tampered_tokens() {
    let config = JwtConfig::new(
        "test-secret-key-at-least-32-bytes",
        "app",
        Duration::from_secs(600),
    );
    let jwt = JwtService::new(config.clone());
    let user = test_user();

    // Missing Authorization header -> 401
    let resp = build_app(jwt.clone())
        .oneshot(
            Request::builder()
                .uri("/me")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("call app");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Wrong scheme -> 401
    let resp = build_app(jwt.clone())
        .oneshot(
            Request::builder()
                .uri("/me")
                .header(header::AUTHORIZATION, "Basic dXNlcjpwYXNz")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("call app");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Expired token -> 401
    let expired_claims = JwtClaims {
        sub: user.id.to_string(),
        user_id: user.id,
        uuid: user.uuid,
        email: user.email.clone(),
        iss: "app".to_owned(),
        iat: Utc::now().timestamp() - 300,
        exp: Utc::now().timestamp() - 60,
    };
    let expired_token = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &expired_claims,
        &EncodingKey::from_secret(config.secret().as_bytes()),
    )
    .expect("encode expired");

    let resp = build_app(jwt.clone())
        .oneshot(
            Request::builder()
                .uri("/me")
                .header(header::AUTHORIZATION, format!("Bearer {expired_token}"))
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("call app");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Tampered token -> 401
    let mut tampered = jwt.sign(&user).expect("sign valid");
    let last = if tampered.ends_with('x') { 'y' } else { 'x' };
    tampered.pop();
    tampered.push(last);

    let resp = build_app(jwt)
        .oneshot(
            Request::builder()
                .uri("/me")
                .header(header::AUTHORIZATION, format!("Bearer {tampered}"))
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("call app");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
