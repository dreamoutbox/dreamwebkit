use std::future::Future;
use std::pin::Pin;

use axum::extract::{Request, State};
use axum::middleware::{self, FromFnLayer, Next};
use axum::response::Response;
use http::header;

use crate::JwtService;
use crate::UserError;
use crate::axum::{AuthRejection, AuthUser};

type JwtMiddlewareFuture = Pin<Box<dyn Future<Output = Result<Response, AuthRejection>> + Send>>;
type JwtMiddlewareFn = fn(State<JwtService>, Request, Next) -> JwtMiddlewareFuture;

/// Returns an Axum middleware layer that authenticates requests using an
/// `Authorization: Bearer <token>` header.
///
/// Apply directly with `.layer(jwt_auth_middleware(jwt))` or
/// `.route_layer(jwt_auth_middleware(jwt))`.
///
/// On success, inserts [`AuthUser`] into request extensions for downstream handlers.
/// Returns HTTP `401 Unauthorized` when the header is missing, malformed, expired, or invalid.
pub fn jwt_auth_middleware(
    jwt: JwtService,
) -> FromFnLayer<JwtMiddlewareFn, JwtService, (State<JwtService>, Request)> {
    middleware::from_fn_with_state(jwt, run_jwt_auth as JwtMiddlewareFn)
}

fn run_jwt_auth(
    State(jwt): State<JwtService>,
    mut request: Request,
    next: Next,
) -> JwtMiddlewareFuture {
    Box::pin(async move {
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
    })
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
