use std::future::Future;
use std::pin::Pin;

use axum::extract::{Request, State};
use axum::middleware::{self, FromFnLayer, Next};
use axum::response::Response;

use crate::axum::session_cookie::extract_cookie;
use crate::axum::{AuthRejection, AuthUser};
use crate::{SessionRepository, SessionService, UserError, UserRepository};

type SessionMiddlewareFuture =
    Pin<Box<dyn Future<Output = Result<Response, AuthRejection>> + Send>>;
type SessionMiddlewareFn<S, U> =
    fn(State<SessionService<S, U>>, Request, Next) -> SessionMiddlewareFuture;

/// Returns an Axum middleware layer that authenticates requests using the configured session
/// cookie.
///
/// Apply directly with `.layer(session_auth_middleware(sessions))` or
/// `.route_layer(session_auth_middleware(sessions))`.
///
/// On success, inserts [`AuthUser`] into request extensions for downstream handlers.
/// Returns HTTP `401 Unauthorized` when the cookie is missing, expired, or revoked.
#[allow(clippy::type_complexity)]
pub fn session_auth_middleware<S, U>(
    sessions: SessionService<S, U>,
) -> FromFnLayer<
    SessionMiddlewareFn<S, U>,
    SessionService<S, U>,
    (State<SessionService<S, U>>, Request),
>
where
    S: SessionRepository + Clone + 'static,
    U: UserRepository + Clone + 'static,
{
    middleware::from_fn_with_state(
        sessions,
        run_session_auth::<S, U> as SessionMiddlewareFn<S, U>,
    )
}

fn run_session_auth<S, U>(
    State(sessions): State<SessionService<S, U>>,
    mut request: Request,
    next: Next,
) -> SessionMiddlewareFuture
where
    S: SessionRepository + 'static,
    U: UserRepository + 'static,
{
    Box::pin(async move {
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
    })
}
