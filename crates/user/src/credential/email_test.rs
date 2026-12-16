use crate::UserError;
use crate::credential::normalize_and_validate_email;

#[test]
fn normalizes_valid_email() {
    let normalized = normalize_and_validate_email("  Alice.Smith+tag@Example.COM \n")
        .expect("valid email should pass");
    assert_eq!(normalized, "alice.smith+tag@example.com");
}

#[test]
fn rejects_malformed_emails() {
    let invalid_cases = [
        "",
        "   ",
        "no-at-sign.com",
        "two@@example.com",
        "@example.com",
        "user@",
        "user@localhost",
        "user@.example.com",
        "user@example.com.",
        "user@example..com",
        "user name@example.com",
    ];

    for raw in invalid_cases {
        let err = normalize_and_validate_email(raw)
            .expect_err(&format!("expected '{raw}' to be rejected"));
        assert!(
            matches!(err, UserError::InvalidEmail(_)),
            "expected InvalidEmail for '{raw}', got {err:?}"
        );
    }
}
