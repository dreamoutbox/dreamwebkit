use crate::UserError;

const MAX_EMAIL_LEN: usize = 254;
const MAX_LOCAL_LEN: usize = 64;

/// Trims whitespace, lowercases, and validates basic RFC-style email structure.
///
/// Rejects empty strings, whitespace/control characters, missing or multiple `@` signs,
/// overly long addresses, and domains without a dot or with leading/trailing dots.
pub fn normalize_and_validate_email(raw: &str) -> Result<String, UserError> {
    let normalized = raw.trim().to_ascii_lowercase();

    if normalized.is_empty() || normalized.len() > MAX_EMAIL_LEN {
        return Err(UserError::InvalidEmail(
            "email must be between 1 and 254 characters".to_owned(),
        ));
    }

    if normalized
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(UserError::InvalidEmail(
            "email must not contain whitespace or control characters".to_owned(),
        ));
    }

    let mut parts = normalized.split('@');
    let Some(local) = parts.next() else {
        return Err(UserError::InvalidEmail("missing local part".to_owned()));
    };
    let Some(domain) = parts.next() else {
        return Err(UserError::InvalidEmail("missing '@' separator".to_owned()));
    };
    if parts.next().is_some() {
        return Err(UserError::InvalidEmail(
            "email must contain a single '@' separator".to_owned(),
        ));
    }

    if local.is_empty() || local.len() > MAX_LOCAL_LEN {
        return Err(UserError::InvalidEmail(
            "local part must be between 1 and 64 characters".to_owned(),
        ));
    }

    if domain.len() < 3
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return Err(UserError::InvalidEmail("invalid domain part".to_owned()));
    }

    Ok(normalized)
}
