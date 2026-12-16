use std::sync::LazyLock;

use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};

use crate::UserError;

/// Minimum accepted plaintext password length in characters.
pub const MIN_PASSWORD_LEN: usize = 8;

/// Maximum accepted plaintext password length in bytes (prevents DoS via huge inputs).
pub const MAX_PASSWORD_LEN: usize = 128;

// Lazily computed valid Argon2id hash used to equalize timing when a login lookup misses.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    hash_password("dreamwebkit-dummy-password-never-used").unwrap_or_else(|_| {
        "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_owned()
    })
});

/// Checks that a plaintext password meets length requirements before hashing.
pub fn validate_password(password: &str) -> Result<(), UserError> {
    let char_count = password.chars().count();
    if char_count < MIN_PASSWORD_LEN {
        return Err(UserError::WeakPassword(format!(
            "password must be at least {MIN_PASSWORD_LEN} characters"
        )));
    }
    if password.len() > MAX_PASSWORD_LEN {
        return Err(UserError::WeakPassword(format!(
            "password must be at most {MAX_PASSWORD_LEN} bytes"
        )));
    }
    Ok(())
}

/// Hashes a plaintext password using Argon2id with a random cryptographic salt.
pub fn hash_password(password: &str) -> Result<String, UserError> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|err| UserError::PasswordHash(err.to_string()))?;
    Ok(hash.to_string())
}

/// Verifies a plaintext password against an Argon2id PHC hash string.
///
/// Returns `Ok(true)` if the password matches, `Ok(false)` if it does not match,
/// or `Err(UserError::PasswordHash)` if the stored hash is malformed.
pub fn verify_password(password: &str, hash: &str) -> Result<bool, UserError> {
    let parsed = PasswordHash::new(hash).map_err(|err| UserError::PasswordHash(err.to_string()))?;
    let argon2 = Argon2::default();
    match argon2.verify_password(password.as_bytes(), &parsed) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(err) => Err(UserError::PasswordHash(err.to_string())),
    }
}

/// Runs an Argon2id verification against a dummy hash to mitigate user-enumeration timing leaks.
pub fn dummy_verify_password(password: &str) {
    // Result is intentionally ignored; the purpose is solely to expend Argon2id work.
    let _ = verify_password(password, &DUMMY_HASH);
}
