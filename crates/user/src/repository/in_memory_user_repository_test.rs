use uuid::Uuid;

use crate::{InMemoryUserRepository, NewUser, UserError, UserRepository};

#[tokio::test]
async fn create_find_and_update_password() {
    let repo = InMemoryUserRepository::new();

    let created = repo
        .create(NewUser::new(
            "alice@example.com".to_owned(),
            "hash-1".to_owned(),
        ))
        .await
        .expect("create user");

    assert_eq!(created.id, 1);
    assert_eq!(created.email, "alice@example.com");

    // Password hash must not leak via Debug or JSON serialization.
    let debug_str = format!("{created:?}");
    assert!(
        !debug_str.contains("hash-1"),
        "Debug output leaked password_hash"
    );
    let json = serde_json::to_string(&created).expect("serialize user");
    assert!(!json.contains("hash-1"), "JSON output leaked password_hash");

    let by_id = repo.find_by_id(created.id).await.expect("find by id");
    assert_eq!(by_id, Some(created.clone()));

    let by_uuid = repo.find_by_uuid(created.uuid).await.expect("find by uuid");
    assert_eq!(by_uuid, Some(created.clone()));

    let by_email = repo
        .find_by_email("ALICE@EXAMPLE.COM")
        .await
        .expect("find by email");
    assert_eq!(by_email, Some(created.clone()));

    repo.update_password(created.id, "hash-2")
        .await
        .expect("update password");
    let updated = repo
        .find_by_id(created.id)
        .await
        .expect("find updated")
        .expect("user exists");
    assert_eq!(updated.password_hash, "hash-2");

    // Unknown user lookup/update behavior.
    assert!(
        repo.find_by_uuid(Uuid::new_v4())
            .await
            .expect("find missing uuid")
            .is_none()
    );
    let missing_err = repo
        .update_password(999, "hash-3")
        .await
        .expect_err("updating missing user must error");
    assert!(matches!(missing_err, UserError::UserNotFound));
}

#[tokio::test]
async fn rejects_duplicate_email_case_insensitively() {
    let repo = InMemoryUserRepository::new();
    repo.create(NewUser::new("bob@example.com".to_owned(), "h1".to_owned()))
        .await
        .expect("first create");

    let dup_err = repo
        .create(NewUser::new("BOB@EXAMPLE.COM".to_owned(), "h2".to_owned()))
        .await
        .expect_err("duplicate email must fail");
    assert!(matches!(dup_err, UserError::EmailAlreadyExists));
}
