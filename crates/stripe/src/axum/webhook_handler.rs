use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use http::{HeaderMap, StatusCode};
use serde::Serialize;

use crate::StripeError;
use crate::axum::WebhookState;

const STRIPE_SIGNATURE_HEADER: &str = "stripe-signature";

#[derive(Serialize)]
struct WebhookAck {
    received: bool,
    event_id: String,
}

#[derive(Serialize)]
struct WebhookErrorBody {
    error: String,
}

/// Axum route handler for receiving Stripe webhooks.
///
/// - Returns `200 OK` when the signature is valid and all registered handlers succeed.
/// - Returns `400 Bad Request` when the `Stripe-Signature` header is missing, invalid, or
///   the JSON payload is malformed.
/// - Returns `500 Internal Server Error` when a registered handler fails, signaling Stripe
///   to retry delivery.
pub async fn stripe_webhook_handler(
    State(state): State<WebhookState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(signature) = headers
        .get(STRIPE_SIGNATURE_HEADER)
        .and_then(|value| value.to_str().ok())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(WebhookErrorBody {
                error: "missing Stripe-Signature header".to_owned(),
            }),
        )
            .into_response();
    };

    match state
        .dispatcher()
        .handle_webhook(state.webhook_secret(), signature, &body)
        .await
    {
        Ok(event) => (
            StatusCode::OK,
            Json(WebhookAck {
                received: true,
                event_id: event.id,
            }),
        )
            .into_response(),
        Err(err @ (StripeError::InvalidSignature(_) | StripeError::Deserialize(_))) => {
            tracing::warn!(error = %err, "rejected invalid stripe webhook");
            (
                StatusCode::BAD_REQUEST,
                Json(WebhookErrorBody {
                    error: err.to_string(),
                }),
            )
                .into_response()
        }
        Err(err) => {
            tracing::error!(error = %err, "stripe webhook handler error");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(WebhookErrorBody {
                    error: "webhook processing failed".to_owned(),
                }),
            )
                .into_response()
        }
    }
}
