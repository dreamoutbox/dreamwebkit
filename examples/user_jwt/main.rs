use std::env;
use std::net::SocketAddr;
use std::time::Duration;

use anyhow::Result;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use dreamwebkit::user::axum::{AuthUser, jwt_auth_middleware};
use dreamwebkit::user::{
    JwtConfig, JwtService, LoginIdentifier, PgUserRepository, UserError, UserService, migrate,
};
use http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    users: UserService<PgUserRepository>,
    jwt: JwtService,
}

#[derive(Deserialize)]
struct CredentialsBody {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct TokenResponse {
    token: String,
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

    match state.jwt.sign(&user) {
        Ok(token) => (StatusCode::OK, Json(TokenResponse { token })).into_response(),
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
    let jwt_secret =
        env::var("JWT_SECRET").unwrap_or_else(|_| "dev-only-secret-change-in-prod-32b".to_owned());
    let bind_addr: SocketAddr = env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_owned())
        .parse()?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;
    migrate(&pool).await?;

    let jwt = JwtService::new(JwtConfig::new(
        jwt_secret,
        "dreamwebkit-example",
        Duration::from_secs(3600),
    ));
    let state = AppState {
        users: UserService::new(PgUserRepository::new(pool)),
        jwt: jwt.clone(),
    };

    let protected = Router::new()
        .route("/me", get(me))
        .layer(middleware::from_fn_with_state(jwt, jwt_auth_middleware));

    let app = Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .merge(protected)
        .with_state(state);

    let listener = TcpListener::bind(bind_addr).await?;
    tracing::info!(%bind_addr, "user_jwt example listening");
    axum::serve(listener, app).await?;
    Ok(())
}
