use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::axum::session_cookie::extract_cookie;
use crate::axum::{AuthRejection, AuthUser};
use crate::{SessionRepository, SessionService, UserError, UserRepository};

/// Axum middleware that authenticates requests using the configured session cookie.
///
/// On success, inserts [`AuthUser`] into request extensions for downstream handlers.
/// Returns HTTP `401 Unauthorized` when the cookie is missing, expired, or revoked.
pub async fn session_auth_middleware<S, U>(
    State(sessions): State<SessionService<S, U>>,
    mut request: Request,
    next: Next,
) -> Result<Response, AuthRejection>
where
    S: SessionRepository,
    U: UserRepository,
{
    let raw_token = extract_cookie(request.headers(), &sessions.cookie_config().name)
        .ok_or_else(|| AuthRejection::new("missing session cookie"))?;

    let user = sessions
        .authenticate_token(&raw_token)
        .await
        .map_err(|err| match err {
            UserError::TokenExpired => AuthRejection::new("session expired"),
            _ => AuthRejection::new("invalid session"),
        })?;

    request.extensions_mut().insert(AuthUser::from_user(&user));

    Ok(next.run(request).await)
}
