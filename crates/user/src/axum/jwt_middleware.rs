use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use http::header;

use crate::JwtService;
use crate::UserError;
use crate::axum::{AuthRejection, AuthUser};

/// Axum middleware that authenticates requests using an `Authorization: Bearer <token>` header.
///
/// On success, inserts [`AuthUser`] into request extensions for downstream handlers.
/// Returns HTTP `401 Unauthorized` when the header is missing, malformed, expired, or invalid.
pub async fn jwt_auth_middleware(
    State(jwt): State<JwtService>,
    mut request: Request,
    next: Next,
) -> Result<Response, AuthRejection> {
    let raw_header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| AuthRejection::new("missing authorization header"))?;

    let token = parse_bearer_token(raw_header)
        .ok_or_else(|| AuthRejection::new("invalid authorization header format"))?;

    let claims = jwt.verify(token).map_err(|err| match err {
        UserError::TokenExpired => AuthRejection::new("token expired"),
        _ => AuthRejection::new("invalid token"),
    })?;

    request
        .extensions_mut()
        .insert(AuthUser::from_claims(claims));

    Ok(next.run(request).await)
}

fn parse_bearer_token(header_value: &str) -> Option<&str> {
    let trimmed = header_value.trim();
    let (scheme, token) = trimmed.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    if token.is_empty() { None } else { Some(token) }
}
