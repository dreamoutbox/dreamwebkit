#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::env;

use dreamwebkit_user::{
    InMemoryUserRepository, LoginIdentifier, PgUserRepository, UserError, UserRepository,
    UserService, migrate,
};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use uuid::Uuid;

const DEFAULT_DATABASE_URL: &str = "postgres://dream:dream@localhost:5432/dream";

async fn create_isolated_schema() -> (PgPool, PgPool, String) {
    let url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .expect("connect admin postgres");

    let schema = format!("test_user_{}", Uuid::new_v4().simple());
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
        .expect("connect isolated schema pool");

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

async fn run_service_contract_suite<R: UserRepository>(service: &UserService<R>) {
    let registered = service
        .register("  Alice@Example.COM ", "super-secret-pass")
        .await
        .expect("register user");
    assert_eq!(registered.email, "alice@example.com");
    assert!(registered.id > 0);

    // Duplicate email (case-insensitive) fails cleanly.
    let dup_err = service
        .register("alice@example.com", "another-valid-pass")
        .await
        .expect_err("duplicate email must fail");
    assert!(matches!(dup_err, UserError::EmailAlreadyExists));

    // Lookups by id, uuid, and email all return the same user.
    let by_id = service
        .get_by_id(registered.id)
        .await
        .expect("get_by_id")
        .expect("user exists");
    assert_eq!(by_id.uuid, registered.uuid);

    let by_uuid = service
        .get_by_uuid(registered.uuid)
        .await
        .expect("get_by_uuid")
        .expect("user exists");
    assert_eq!(by_uuid.id, registered.id);

    let by_email = service
        .get_by_email("ALICE@example.com")
        .await
        .expect("get_by_email")
        .expect("user exists");
    assert_eq!(by_email.id, registered.id);

    // Core authenticate primitive works for valid password and rejects wrong password/missing id.
    let authed = service
        .authenticate(registered.id, "super-secret-pass")
        .await
        .expect("authenticate valid");
    assert_eq!(authed.id, registered.id);

    let bad_auth = service
        .authenticate(registered.id, "wrong-password")
        .await
        .expect_err("authenticate wrong password");
    assert!(matches!(bad_auth, UserError::InvalidCredentials));

    let missing_auth = service
        .authenticate(999_999, "super-secret-pass")
        .await
        .expect_err("authenticate unknown id");
    assert!(matches!(missing_auth, UserError::InvalidCredentials));

    // Login by email and uuid succeed with right password.
    let logged_in_email = service
        .login(
            LoginIdentifier::email("ALICE@example.com"),
            "super-secret-pass",
        )
        .await
        .expect("login by email");
    assert_eq!(logged_in_email.id, registered.id);

    let logged_in_uuid = service
        .login(LoginIdentifier::uuid(registered.uuid), "super-secret-pass")
        .await
        .expect("login by uuid");
    assert_eq!(logged_in_uuid.id, registered.id);

    // Wrong password and unknown user return the exact same error variant/message.
    let wrong_pass_err = service
        .login(
            LoginIdentifier::email("alice@example.com"),
            "wrong-password",
        )
        .await
        .expect_err("wrong password must fail");
    let unknown_user_err = service
        .login(
            LoginIdentifier::email("nobody@example.com"),
            "super-secret-pass",
        )
        .await
        .expect_err("unknown email must fail");

    assert!(matches!(wrong_pass_err, UserError::InvalidCredentials));
    assert!(matches!(unknown_user_err, UserError::InvalidCredentials));
    assert_eq!(
        wrong_pass_err.to_string(),
        unknown_user_err.to_string(),
        "unknown user and wrong password must produce identical error messages"
    );
}

#[tokio::test]
async fn in_memory_user_service_contract() {
    let service = UserService::new(InMemoryUserRepository::new());
    run_service_contract_suite(&service).await;
}

#[tokio::test]
async fn postgres_user_service_and_consumer_foreign_key() {
    let (admin, pool, schema) = create_isolated_schema().await;

    let report = migrate(&pool).await.expect("run user migrations");
    assert!(
        report.applied.contains(&1),
        "users table migration must be applied"
    );

    let service = UserService::new(PgUserRepository::new(pool.clone()));
    run_service_contract_suite(&service).await;

    // Verify a consumer table can link to users(id) via a foreign key.
    sqlx::query(
        "CREATE TABLE consumer_profiles (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            user_id BIGINT NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
            display_name TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .expect("create consumer extension table with FK to users.id");

    let user = service
        .get_by_email("alice@example.com")
        .await
        .expect("lookup alice")
        .expect("alice exists");

    let profile_id: i64 = sqlx::query_scalar(
        "INSERT INTO consumer_profiles (user_id, display_name)
         VALUES ($1, 'Alice W.')
         RETURNING id",
    )
    .bind(user.id)
    .fetch_one(&pool)
    .await
    .expect("insert consumer profile linked to users.id");
    assert_eq!(profile_id, 1);

    cleanup_schema(admin, pool, schema).await;
}
