use axum::Json;
use axum::response::{IntoResponse, Response};
use http::StatusCode;
use serde::Serialize;

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

/// HTTP 401 rejection returned by Axum auth middleware and [`crate::axum::AuthUser`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthRejection {
    message: String,
}

impl AuthRejection {
    /// Creates a new 401 rejection with a client-safe error message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Returns the rejection error message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl IntoResponse for AuthRejection {
    fn into_response(self) -> Response {
        (
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}
