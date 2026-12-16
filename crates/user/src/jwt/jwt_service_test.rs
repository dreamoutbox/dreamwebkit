use std::time::Duration;

use chrono::Utc;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use uuid::Uuid;

use crate::{JwtClaims, JwtConfig, JwtService, User, UserError, sign_jwt, verify_jwt};

fn sample_user() -> User {
    let now = Utc::now();
    User {
        id: 42,
        uuid: Uuid::new_v4(),
        email: "alice@example.com".to_owned(),
        password_hash: "redacted".to_owned(),
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn sign_and_verify_roundtrip() {
    let config = JwtConfig::new(
        "super-secret-key-32-bytes-minimum",
        "dreamwebkit",
        Duration::from_secs(3600),
    );
    let service = JwtService::new(config.clone());
    let user = sample_user();

    let token = service.sign(&user).expect("sign jwt");
    let claims = service.verify(&token).expect("verify jwt");

    assert_eq!(claims.sub, "42");
    assert_eq!(claims.user_id, user.id);
    assert_eq!(claims.uuid, user.uuid);
    assert_eq!(claims.email, user.email);
    assert_eq!(claims.iss, "dreamwebkit");
    assert!(claims.exp > claims.iat);

    // Free functions produce equivalent behavior.
    let direct_token = sign_jwt(&config, &user).expect("sign via free fn");
    let direct_claims = verify_jwt(&config, &direct_token).expect("verify via free fn");
    assert_eq!(direct_claims.user_id, user.id);
}

#[test]
fn rejects_expired_token() {
    let config = JwtConfig::new("super-secret-key", "dreamwebkit", Duration::from_secs(60));
    let user = sample_user();
    let expired_claims = JwtClaims {
        sub: user.id.to_string(),
        user_id: user.id,
        uuid: user.uuid,
        email: user.email,
        iss: "dreamwebkit".to_owned(),
        iat: Utc::now().timestamp() - 120,
        exp: Utc::now().timestamp() - 10,
    };
    let token = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &expired_claims,
        &EncodingKey::from_secret(config.secret().as_bytes()),
    )
    .expect("encode expired jwt");

    let err = verify_jwt(&config, &token).expect_err("expired jwt must fail");
    assert!(matches!(err, UserError::TokenExpired));
}

#[test]
fn rejects_wrong_secret_wrong_issuer_and_tampered_payload() {
    let config = JwtConfig::new("secret-one", "issuer-a", Duration::from_secs(600));
    let wrong_secret = JwtConfig::new("secret-two", "issuer-a", Duration::from_secs(600));
    let wrong_issuer = JwtConfig::new("secret-one", "issuer-b", Duration::from_secs(600));
    let user = sample_user();

    let token = sign_jwt(&config, &user).expect("sign jwt");

    assert!(matches!(
        verify_jwt(&wrong_secret, &token),
        Err(UserError::InvalidToken(_))
    ));
    assert!(matches!(
        verify_jwt(&wrong_issuer, &token),
        Err(UserError::InvalidToken(_))
    ));

    let mut tampered = token.clone();
    let replacement = if tampered.ends_with('a') { 'b' } else { 'a' };
    tampered.pop();
    tampered.push(replacement);
    assert!(matches!(
        verify_jwt(&config, &tampered),
        Err(UserError::InvalidToken(_))
    ));
}
