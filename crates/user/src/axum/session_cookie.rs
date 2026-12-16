use http::HeaderMap;
use http::header::{self, HeaderName, HeaderValue};

use crate::{CookieConfig, SessionRepository, SessionService, UserError, UserRepository};

/// Builds a `(Set-Cookie, HeaderValue)` header pair storing `raw_token`.
pub fn set_cookie_header(
    config: &CookieConfig,
    raw_token: &str,
) -> Result<(HeaderName, HeaderValue), UserError> {
    let raw = config.build_set_cookie_header(raw_token);
    let value = HeaderValue::from_str(&raw)
        .map_err(|err| UserError::InvalidToken(format!("invalid cookie header value: {err}")))?;
    Ok((header::SET_COOKIE, value))
}

/// Builds a `(Set-Cookie, HeaderValue)` header pair that clears the configured cookie.
///
/// Works for both session cookies and JWT cookies during logout.
pub fn clear_cookie_header(config: &CookieConfig) -> Result<(HeaderName, HeaderValue), UserError> {
    let raw = config.build_clear_cookie_header();
    let value = HeaderValue::from_str(&raw)
        .map_err(|err| UserError::InvalidToken(format!("invalid cookie header value: {err}")))?;
    Ok((header::SET_COOKIE, value))
}

/// Extracts the value of the cookie named `cookie_name` from HTTP `Cookie` headers.
#[must_use]
pub fn extract_cookie(headers: &HeaderMap, cookie_name: &str) -> Option<String> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(raw) = value.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let Some((name, val)) = pair.split_once('=') else {
                continue;
            };
            if name.trim() == cookie_name {
                return Some(val.trim().to_owned());
            }
        }
    }
    None
}

/// Revokes the session present in `headers` (if any) and returns a clearing `Set-Cookie` header.
pub async fn logout_session<S, U>(
    service: &SessionService<S, U>,
    headers: &HeaderMap,
) -> Result<(HeaderName, HeaderValue), UserError>
where
    S: SessionRepository,
    U: UserRepository,
{
    if let Some(token) = extract_cookie(headers, &service.cookie_config().name) {
        service.revoke_session(&token).await?;
    }
    clear_cookie_header(service.cookie_config())
}
