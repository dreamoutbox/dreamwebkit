#![cfg(feature = "axum")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use dreamwebkit_user::axum::{
    AuthUser, logout_session, session_auth_middleware, set_cookie_header,
};
use dreamwebkit_user::{
    CookieConfig, LoginIdentifier, PgSessionRepository, PgUserRepository, SameSite, SessionService,
    UserService, migrate,
};
use http::{HeaderMap, Request, StatusCode, header};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use tower::ServiceExt;
use uuid::Uuid;

const DEFAULT_DATABASE_URL: &str = "postgres://dream:dream@localhost:5432/dream";

#[derive(Clone)]
struct AppState {
    users: UserService<PgUserRepository>,
    sessions: SessionService<PgSessionRepository, PgUserRepository>,
}

async fn login_handler(State(state): State<AppState>) -> impl IntoResponse {
    let user = state
        .users
        .login(
            LoginIdentifier::email("session-user@example.com"),
            "valid-password-123",
        )
        .await
        .expect("login succeeds");
    let created = state
        .sessions
        .create_session(user.id)
        .await
        .expect("create session");
    let cookie = set_cookie_header(state.sessions.cookie_config(), &created.raw_token)
        .expect("build cookie");
    (StatusCode::OK, [cookie], Json(AuthUser::from_user(&user)))
}

async fn me_handler(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

async fn logout_handler(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let clear = logout_session(&state.sessions, &headers)
        .await
        .expect("logout session");
    (StatusCode::NO_CONTENT, [clear])
}

fn build_router(state: AppState) -> Router {
    let protected =
        Router::new()
            .route("/me", get(me_handler))
            .layer(middleware::from_fn_with_state(
                state.sessions.clone(),
                session_auth_middleware,
            ));

    Router::new()
        .route("/login", post(login_handler))
        .route("/logout", post(logout_handler))
        .merge(protected)
        .with_state(state)
}

async fn create_isolated_schema() -> (PgPool, PgPool, String) {
    let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .expect("connect postgres");

    let schema = format!("test_sess_{}", Uuid::new_v4().simple());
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

    (admin, pool, schema)
}

async fn cleanup_schema(admin: PgPool, pool: PgPool, schema: String) {
    pool.close().await;
    admin
        .execute(format!("DROP SCHEMA IF EXISTS {schema} CASCADE").as_str())
        .await
        .expect("drop schema");
    admin.close().await;
}

#[tokio::test]
async fn login_protected_route_logout_and_401_flow() {
    let (admin, pool, schema) = create_isolated_schema().await;
    migrate(&pool).await.expect("run user migrations");

    let user_repo = PgUserRepository::new(pool.clone());
    let session_repo = PgSessionRepository::new(pool.clone());
    let users = UserService::new(user_repo.clone());
    let cookie_cfg = CookieConfig::new("dwk_session", Duration::from_secs(3600))
        .with_secure(true)
        .with_http_only(true)
        .with_same_site(SameSite::Strict);
    let sessions = SessionService::new(session_repo, user_repo, cookie_cfg);

    let registered = users
        .register("session-user@example.com", "valid-password-123")
        .await
        .expect("register user");

    let state = AppState { users, sessions };

    // 1. Login sets session cookie with configured flags.
    let login_resp = build_router(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/login")
                .body(Body::empty())
                .expect("build login req"),
        )
        .await
        .expect("login call");
    assert_eq!(login_resp.status(), StatusCode::OK);

    let set_cookie = login_resp
        .headers()
        .get(header::SET_COOKIE)
        .expect("Set-Cookie header present")
        .to_str()
        .expect("utf8 cookie");
    assert!(set_cookie.starts_with("dwk_session="));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("Secure"));
    assert!(set_cookie.contains("SameSite=Strict"));
    assert!(set_cookie.contains("Max-Age=3600"));

    let cookie_pair = set_cookie
        .split(';')
        .next()
        .expect("cookie key=value")
        .to_owned();

    // 2. Protected route succeeds with valid cookie.
    let me_resp = build_router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/me")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .expect("build /me req"),
        )
        .await
        .expect("/me call");
    assert_eq!(me_resp.status(), StatusCode::OK);
    let body = to_bytes(me_resp.into_body(), usize::MAX)
        .await
        .expect("read body");
    let authed: AuthUser = serde_json::from_slice(&body).expect("parse AuthUser");
    assert_eq!(authed.id, registered.id);
    assert_eq!(authed.email, "session-user@example.com");

    // 3. Missing cookie -> 401.
    let unauth_resp = build_router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/me")
                .body(Body::empty())
                .expect("build unauth req"),
        )
        .await
        .expect("unauth call");
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

    // 4. Logout deletes session and emits clearing Set-Cookie header.
    let logout_resp = build_router(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/logout")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .expect("build logout req"),
        )
        .await
        .expect("logout call");
    assert_eq!(logout_resp.status(), StatusCode::NO_CONTENT);
    let clear_cookie = logout_resp
        .headers()
        .get(header::SET_COOKIE)
        .expect("clearing Set-Cookie header")
        .to_str()
        .expect("utf8 clear cookie");
    assert!(clear_cookie.starts_with("dwk_session=;"));
    assert!(clear_cookie.contains("Max-Age=0"));

    // 5. Reusing the logged-out cookie returns 401.
    let after_logout_resp = build_router(state)
        .oneshot(
            Request::builder()
                .uri("/me")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .expect("build post-logout req"),
        )
        .await
        .expect("post-logout call");
    assert_eq!(after_logout_resp.status(), StatusCode::UNAUTHORIZED);

    cleanup_schema(admin, pool, schema).await;
}

#[tokio::test]
async fn expired_session_cookie_is_rejected() {
    let (admin, pool, schema) = create_isolated_schema().await;
    migrate(&pool).await.expect("run user migrations");

    let user_repo = PgUserRepository::new(pool.clone());
    let session_repo = PgSessionRepository::new(pool.clone());
    let users = UserService::new(user_repo.clone());
    let expired_cfg = CookieConfig::new("dwk_session", Duration::from_secs(0));
    let sessions = SessionService::new(session_repo, user_repo, expired_cfg);

    let registered = users
        .register("expired-session@example.com", "valid-password-123")
        .await
        .expect("register");
    let created = sessions
        .create_session(registered.id)
        .await
        .expect("create zero-ttl session");

    let app = Router::new()
        .route("/me", get(me_handler))
        .layer(middleware::from_fn_with_state(
            sessions,
            session_auth_middleware,
        ));

    let resp = app
        .oneshot(
            Request::builder()
                .uri("/me")
                .header(header::COOKIE, format!("dwk_session={}", created.raw_token))
                .body(Body::empty())
                .expect("build req"),
        )
        .await
        .expect("call app");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    cleanup_schema(admin, pool, schema).await;
}
