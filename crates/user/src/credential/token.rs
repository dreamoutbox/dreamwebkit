use argon2::password_hash::rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

const TOKEN_ENTROPY_BYTES: usize = 32;

/// Generates a 256-bit cryptographically random opaque token encoded as lowercase hex.
#[must_use]
pub fn generate_random_token() -> String {
    let mut bytes = [0u8; TOKEN_ENTROPY_BYTES];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Computes the lowercase hex SHA-256 digest of a raw opaque token for safe database storage.
#[must_use]
pub fn hash_token(raw_token: &str) -> String {
    let digest = Sha256::digest(raw_token.as_bytes());
    hex::encode(digest)
}
