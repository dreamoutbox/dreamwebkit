use std::env;

use anyhow::Result;
use dreamwebkit::user::{PgUserRepository, UserService, migrate};
use sqlx::Row;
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

    // 1. Run dreamwebkit's built-in user migrations first.
    migrate(&pool).await?;

    // 2. Host application owns its own extension table referencing users(id).
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS example_user_profiles (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            user_id BIGINT NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
            display_name TEXT NOT NULL,
            bio TEXT NOT NULL DEFAULT ''
        )",
    )
    .execute(&pool)
    .await?;

    let users = UserService::new(PgUserRepository::new(pool.clone()));
    let email = format!("alice-{}@example.com", Uuid::new_v4().simple());
    let user = users.register(&email, "strong-pass-123").await?;

    sqlx::query(
        "INSERT INTO example_user_profiles (user_id, display_name, bio)
         VALUES ($1, $2, $3)",
    )
    .bind(user.id)
    .bind("Alice Wonder")
    .bind("Rust & Axum builder")
    .execute(&pool)
    .await?;

    let row = sqlx::query(
        "SELECT u.id, u.uuid, u.email, p.display_name, p.bio
         FROM users u
         JOIN example_user_profiles p ON p.user_id = u.id
         WHERE u.id = $1",
    )
    .bind(user.id)
    .fetch_one(&pool)
    .await?;

    let id: i64 = row.try_get("id")?;
    let uuid: Uuid = row.try_get("uuid")?;
    let email: String = row.try_get("email")?;
    let display_name: String = row.try_get("display_name")?;
    tracing::info!(id, %uuid, %email, %display_name, "loaded joined user profile");

    Ok(())
}
