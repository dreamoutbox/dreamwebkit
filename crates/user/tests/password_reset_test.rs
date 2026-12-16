#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;
use std::time::Duration;

use dreamwebkit_email::MockEmailSender;
use dreamwebkit_user::{
    InMemoryPasswordResetRepository, InMemoryUserRepository, LoginIdentifier, PasswordResetConfig,
    PasswordResetRepository, PasswordResetService, PgPasswordResetRepository, PgUserRepository,
    UserError, UserRepository, UserService, migrate,
};
use sqlx::Executor;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

const DEFAULT_DATABASE_URL: &str = "postgres://dream:dream@localhost:5432/dream";

fn extract_token_from_body(body: &str) -> String {
    let (_, after) = body
        .split_once("?token=")
        .expect("reset email body must contain ?token=");
    after
        .split_whitespace()
        .next()
        .expect("token value present")
        .to_owned()
}

async fn run_reset_contract<U, R>(users_repo: U, tokens_repo: R)
where
    U: UserRepository + Clone,
    R: PasswordResetRepository + Clone,
{
    let user_service = UserService::new(users_repo.clone());
    let sender = MockEmailSender::new();
    let config = PasswordResetConfig::new("https://app.example.com/reset");
    let reset_service = PasswordResetService::new(
        users_repo.clone(),
        tokens_repo.clone(),
        sender.clone(),
        config,
    );

    let user = user_service
        .register("reset-me@example.com", "old-password-123")
        .await
        .expect("register user");

    // Unknown email succeeds silently without sending any email (no user enumeration).
    reset_service
        .request_password_reset("does-not-exist@example.com")
        .await
        .expect("unknown email should return Ok");
    assert!(
        sender.sent_messages().expect("read mock").is_empty(),
        "no email should be sent for unknown user"
    );

    // Known email sends reset link.
    reset_service
        .request_password_reset("RESET-ME@example.com")
        .await
        .expect("known email request succeeds");
    let messages = sender.sent_messages().expect("read mock");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].to, "reset-me@example.com");
    assert!(messages[0].html_body.is_some());

    let raw_token = extract_token_from_body(&messages[0].text_body);

    // Weak new password is rejected WITHOUT burning the token.
    let weak_err = reset_service
        .reset_password(&raw_token, "short")
        .await
        .expect_err("weak password must fail");
    assert!(matches!(weak_err, UserError::WeakPassword(_)));

    // Valid new password succeeds and updates stored credentials.
    let updated_user_id = reset_service
        .reset_password(&raw_token, "brand-new-password-456")
        .await
        .expect("reset password succeeds");
    assert_eq!(updated_user_id, user.id);

    // Old password fails; new password logs in.
    assert!(matches!(
        user_service
            .login(
                LoginIdentifier::email("reset-me@example.com"),
                "old-password-123"
            )
            .await,
        Err(UserError::InvalidCredentials)
    ));
    let logged_in = user_service
        .login(
            LoginIdentifier::email("reset-me@example.com"),
            "brand-new-password-456",
        )
        .await
        .expect("login with new password");
    assert_eq!(logged_in.id, user.id);

    // Reusing the same token fails with ResetTokenAlreadyUsed.
    let reuse_err = reset_service
        .reset_password(&raw_token, "another-password-789")
        .await
        .expect_err("reused token must fail");
    assert!(matches!(reuse_err, UserError::ResetTokenAlreadyUsed));

    // Expired token (TTL = 0) is rejected with TokenExpired.
    sender.clear().expect("clear mock");
    let expired_config =
        PasswordResetConfig::new("https://app.example.com/reset").with_ttl(Duration::from_secs(0));
    let expired_service =
        PasswordResetService::new(users_repo, tokens_repo, sender.clone(), expired_config);
    expired_service
        .request_password_reset("reset-me@example.com")
        .await
        .expect("issue zero-ttl reset token");
    let expired_msg = sender
        .last_message()
        .expect("read last")
        .expect("email sent");
    let expired_token = extract_token_from_body(&expired_msg.text_body);

    let expired_err = expired_service
        .reset_password(&expired_token, "yet-another-password-000")
        .await
        .expect_err("expired token must fail");
    assert!(matches!(expired_err, UserError::TokenExpired));
}

#[tokio::test]
async fn in_memory_password_reset_flow() {
    run_reset_contract(
        InMemoryUserRepository::new(),
        InMemoryPasswordResetRepository::new(),
    )
    .await;
}

#[tokio::test]
async fn postgres_password_reset_flow() {
    let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .expect("connect postgres");

    let schema = format!("test_reset_{}", Uuid::new_v4().simple());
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

    migrate(&pool).await.expect("run user migrations");

    run_reset_contract(
        PgUserRepository::new(pool.clone()),
        PgPasswordResetRepository::new(pool.clone()),
    )
    .await;

    pool.close().await;
    admin
        .execute(format!("DROP SCHEMA IF EXISTS {schema} CASCADE").as_str())
        .await
        .expect("drop schema");
    admin.close().await;
}
