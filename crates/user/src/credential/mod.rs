//! Email normalization/validation, Argon2id password hashing, and opaque token helpers.

mod email;
#[cfg(test)]
mod email_test;
mod password;
#[cfg(test)]
mod password_test;
mod token;

pub use email::normalize_and_validate_email;
pub use password::{
    MAX_PASSWORD_LEN, MIN_PASSWORD_LEN, dummy_verify_password, hash_password, validate_password,
    verify_password,
};
pub use token::{generate_random_token, hash_token};
