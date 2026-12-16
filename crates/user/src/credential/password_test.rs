use crate::UserError;
use crate::credential::{dummy_verify_password, hash_password, validate_password, verify_password};

#[test]
fn hashes_and_verifies_password() {
    let hash_one = hash_password("correct-horse-battery").expect("hash first time");
    let hash_two = hash_password("correct-horse-battery").expect("hash second time");

    assert_ne!(hash_one, hash_two, "salts must produce distinct hashes");
    assert!(
        verify_password("correct-horse-battery", &hash_one).expect("verify matching"),
        "matching password must verify true"
    );
    assert!(
        !verify_password("wrong-password", &hash_one).expect("verify mismatched"),
        "wrong password must verify false"
    );
}

#[test]
fn rejects_short_and_overlong_passwords() {
    let short_err = validate_password("short").expect_err("short password must fail");
    assert!(matches!(short_err, UserError::WeakPassword(_)));

    let huge = "a".repeat(200);
    let huge_err = validate_password(&huge).expect_err("overlong password must fail");
    assert!(matches!(huge_err, UserError::WeakPassword(_)));

    validate_password("valid-pass-123").expect("valid password should pass");
}

#[test]
fn rejects_corrupt_hash_string() {
    let err = verify_password("anything", "not-a-phc-hash").expect_err("corrupt hash must fail");
    assert!(matches!(err, UserError::PasswordHash(_)));
}

#[test]
fn dummy_verify_does_not_panic() {
    dummy_verify_password("some-password");
}
