use std::env;
use std::net::SocketAddr;
use std::time::Duration;

use anyhow::Result;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use dreamwebkit::user::axum::{
    AuthUser, logout_session, session_auth_middleware, set_cookie_header,
};
use dreamwebkit::user::{
    CookieConfig, LoginIdentifier, PgSessionRepository, PgUserRepository, SameSite, SessionService,
    UserError, UserService, migrate,
};
use http::{HeaderMap, StatusCode};
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    users: UserService<PgUserRepository>,
    sessions: SessionService<PgSessionRepository, PgUserRepository>,
}

#[derive(Deserialize)]
struct CredentialsBody {
    email: String,
    password: String,
}

async fn register(
    State(state): State<AppState>,
    Json(payload): Json<CredentialsBody>,
) -> impl IntoResponse {
    match state
        .users
        .register(&payload.email, &payload.password)
        .await
    {
        Ok(user) => (StatusCode::CREATED, Json(AuthUser::from_user(&user))).into_response(),
        Err(UserError::EmailAlreadyExists) => {
            (StatusCode::CONFLICT, "email already registered").into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, err.to_string()).into_response(),
    }
}

async fn login(
    State(state): State<AppState>,
    Json(payload): Json<CredentialsBody>,
) -> impl IntoResponse {
    let user = match state
        .users
        .login(LoginIdentifier::email(payload.email), &payload.password)
        .await
    {
        Ok(user) => user,
        Err(_) => return (StatusCode::UNAUTHORIZED, "invalid credentials").into_response(),
    };

    let created = match state.sessions.create_session(user.id).await {
        Ok(created) => created,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    };

    match set_cookie_header(state.sessions.cookie_config(), &created.raw_token) {
        Ok(cookie) => (StatusCode::OK, [cookie], Json(AuthUser::from_user(&user))).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    match logout_session(&state.sessions, &headers).await {
        Ok(clear_cookie) => (StatusCode::NO_CONTENT, [clear_cookie]).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

async fn me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://dream:dream@localhost:5432/dream".to_owned());
    let bind_addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3001".to_owned())
        .parse()?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;
    migrate(&pool).await?;

    let user_repo = PgUserRepository::new(pool.clone());
    let session_repo = PgSessionRepository::new(pool);
    // Secure=false only for local HTTP development; keep true behind HTTPS in production.
    let cookie_cfg = CookieConfig::new("dream_session", Duration::from_secs(7 * 86_400))
        .with_secure(false)
        .with_same_site(SameSite::Lax);

    let sessions = SessionService::new(session_repo, user_repo.clone(), cookie_cfg);
    let state = AppState {
        users: UserService::new(user_repo),
        sessions: sessions.clone(),
    };

    let protected = Router::new()
        .route("/me", get(me))
        .layer(middleware::from_fn_with_state(
            sessions,
            session_auth_middleware,
        ));

    let app = Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .merge(protected)
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "user_session example listening");
    axum::serve(listener, app).await?;
    Ok(())
}
