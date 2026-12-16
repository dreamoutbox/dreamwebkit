use std::error::Error as StdError;
use std::fmt;
use std::future::Future;

use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::CheckoutSessionRequest;
use crate::CheckoutSessionResponse;
use crate::DEFAULT_CURRENCY;
use crate::EventType;
use crate::RefundRequest;
use crate::RefundResponse;
use crate::StripeError;
use crate::WebhookDispatcher;
use crate::WebhookEvent;

const DEFAULT_STRIPE_BASE_URL: &str = "https://api.stripe.com";

#[derive(Deserialize)]
struct StripeErrorEnvelope {
    error: Option<StripeErrorPayload>,
}

#[derive(Deserialize)]
struct StripeErrorPayload {
    #[serde(rename = "type")]
    error_type: Option<String>,
    code: Option<String>,
    message: Option<String>,
}

/// Async client for calling Stripe REST APIs directly with form-encoded payloads.
#[derive(Clone)]
pub struct StripeService {
    secret_key: String,
    base_url: String,
    http: Client,
    webhooks: WebhookDispatcher,
}

impl StripeService {
    /// Creates a [`StripeService`] targeting the live/test Stripe API (`https://api.stripe.com`).
    pub fn new(secret_key: impl Into<String>) -> Result<Self, StripeError> {
        Self::with_base_url(secret_key, DEFAULT_STRIPE_BASE_URL)
    }

    /// Creates a [`StripeService`] with a custom base URL (useful for `wiremock` tests or proxies).
    pub fn with_base_url(
        secret_key: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Result<Self, StripeError> {
        let key = secret_key.into();
        if key.trim().is_empty() {
            return Err(StripeError::InvalidRequest(
                "stripe secret key must not be empty".to_owned(),
            ));
        }

        let http = Client::builder().build()?;
        let base = base_url.into().trim_end_matches('/').to_owned();

        Ok(Self {
            secret_key: key,
            base_url: base,
            http,
            webhooks: WebhookDispatcher::new(),
        })
    }

    /// Registers an async webhook handler for `event_type` on this service.
    pub fn on_event<F, Fut, E>(&self, event_type: EventType, handler: F)
    where
        F: Fn(WebhookEvent) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), E>> + Send + 'static,
        E: Into<Box<dyn StdError + Send + Sync>> + 'static,
    {
        self.webhooks.on_event(event_type, handler);
    }

    /// Verifies and dispatches an incoming Stripe webhook using the given signing `secret`.
    pub async fn handle_webhook(
        &self,
        secret: &str,
        signature_header: &str,
        payload: &[u8],
    ) -> Result<WebhookEvent, StripeError> {
        self.webhooks
            .handle_webhook(secret, signature_header, payload)
            .await
    }

    /// Returns a reference to the underlying [`WebhookDispatcher`].
    #[must_use]
    pub fn webhook_dispatcher(&self) -> &WebhookDispatcher {
        &self.webhooks
    }

    /// Creates a one-time payment Stripe Checkout Session (`POST /v1/checkout/sessions`).
    pub async fn create_checkout_session(
        &self,
        request: &CheckoutSessionRequest,
    ) -> Result<CheckoutSessionResponse, StripeError> {
        validate_checkout_request(request)?;

        let currency = if request.currency.trim().is_empty() {
            DEFAULT_CURRENCY.to_owned()
        } else {
            request.currency.trim().to_ascii_lowercase()
        };
        let quantity = if request.quantity == 0 {
            1
        } else {
            request.quantity
        };

        let mut form: Vec<(String, String)> = vec![
            ("mode".to_owned(), "payment".to_owned()),
            ("success_url".to_owned(), request.success_url.clone()),
            ("cancel_url".to_owned(), request.cancel_url.clone()),
            ("line_items[0][price_data][currency]".to_owned(), currency),
            (
                "line_items[0][price_data][product_data][name]".to_owned(),
                request.product_name.clone(),
            ),
            (
                "line_items[0][price_data][unit_amount]".to_owned(),
                request.amount_cents.to_string(),
            ),
            ("line_items[0][quantity]".to_owned(), quantity.to_string()),
        ];

        if let Some(description) = &request.description
            && !description.is_empty()
        {
            form.push((
                "line_items[0][price_data][product_data][description]".to_owned(),
                description.clone(),
            ));
        }
        if let Some(reference_id) = &request.client_reference_id
            && !reference_id.is_empty()
        {
            form.push(("client_reference_id".to_owned(), reference_id.clone()));
        }
        if let Some(email) = &request.customer_email
            && !email.is_empty()
        {
            form.push(("customer_email".to_owned(), email.clone()));
        }
        for (key, value) in &request.metadata {
            form.push((format!("metadata[{key}]"), value.clone()));
            form.push((
                format!("payment_intent_data[metadata][{key}]"),
                value.clone(),
            ));
        }

        let response: CheckoutSessionResponse = self
            .post_form(
                "/v1/checkout/sessions",
                &form,
                request.idempotency_key.as_deref(),
            )
            .await?;

        tracing::info!(session_id = %response.id, "created stripe checkout session");
        Ok(response)
    }

    /// Issues a full or partial refund (`POST /v1/refunds`).
    ///
    /// Accepts either a PaymentIntent ID (`pi_...`) or a Charge ID (`ch_...`) in
    /// [`RefundRequest::payment_id`].
    pub async fn refund(&self, request: &RefundRequest) -> Result<RefundResponse, StripeError> {
        let payment_id = request.payment_id.trim();
        if payment_id.is_empty() {
            return Err(StripeError::InvalidRequest(
                "payment_id must not be empty".to_owned(),
            ));
        }
        if let Some(amount) = request.amount_cents
            && amount <= 0
        {
            return Err(StripeError::InvalidRequest(
                "refund amount_cents must be greater than zero".to_owned(),
            ));
        }

        let id_field = if payment_id.starts_with("ch_") {
            "charge"
        } else {
            "payment_intent"
        };

        let mut form: Vec<(String, String)> = vec![(id_field.to_owned(), payment_id.to_owned())];
        if let Some(amount) = request.amount_cents {
            form.push(("amount".to_owned(), amount.to_string()));
        }
        if let Some(reason) = request.reason {
            form.push(("reason".to_owned(), reason.as_str().to_owned()));
        }
        for (key, value) in &request.metadata {
            form.push((format!("metadata[{key}]"), value.clone()));
        }

        let response: RefundResponse = self
            .post_form("/v1/refunds", &form, request.idempotency_key.as_deref())
            .await?;

        tracing::info!(refund_id = %response.id, payment_id, "created stripe refund");
        Ok(response)
    }

    pub(crate) async fn post_form<T: DeserializeOwned>(
        &self,
        path: &str,
        form: &[(String, String)],
        idempotency_key: Option<&str>,
    ) -> Result<T, StripeError> {
        let url = format!("{}{path}", self.base_url);
        let mut req = self
            .http
            .post(&url)
            .bearer_auth(&self.secret_key)
            .form(form);

        if let Some(key) = idempotency_key
            && !key.trim().is_empty()
        {
            req = req.header("Idempotency-Key", key);
        }

        let response = req.send().await?;
        parse_stripe_response(response).await
    }

    // Used by Product/Price methods added in Phase 2.
    #[allow(dead_code)]
    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, StripeError> {
        self.get_with_query(path, &[]).await
    }

    // Used by Product/Price methods added in Phase 2.
    #[allow(dead_code)]
    pub(crate) async fn get_with_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(String, String)],
    ) -> Result<T, StripeError> {
        let url = format!("{}{path}", self.base_url);
        let mut req = self.http.get(&url).bearer_auth(&self.secret_key);
        if !query.is_empty() {
            req = req.query(query);
        }
        let response = req.send().await?;
        parse_stripe_response(response).await
    }

    #[cfg(feature = "subscription")]
    pub(crate) async fn delete<T: DeserializeOwned>(&self, path: &str) -> Result<T, StripeError> {
        let url = format!("{}{path}", self.base_url);
        let response = self
            .http
            .delete(&url)
            .bearer_auth(&self.secret_key)
            .send()
            .await?;
        parse_stripe_response(response).await
    }
}

impl fmt::Debug for StripeService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StripeService")
            .field("secret_key", &"[REDACTED]")
            .field("base_url", &self.base_url)
            .finish()
    }
}

fn validate_checkout_request(request: &CheckoutSessionRequest) -> Result<(), StripeError> {
    if request.product_name.trim().is_empty() {
        return Err(StripeError::InvalidRequest(
            "product_name must not be empty".to_owned(),
        ));
    }
    if request.amount_cents <= 0 {
        return Err(StripeError::InvalidRequest(
            "amount_cents must be greater than zero".to_owned(),
        ));
    }
    if request.success_url.trim().is_empty() || request.cancel_url.trim().is_empty() {
        return Err(StripeError::InvalidRequest(
            "success_url and cancel_url must not be empty".to_owned(),
        ));
    }
    Ok(())
}

async fn parse_stripe_response<T: DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T, StripeError> {
    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        let parsed = serde_json::from_str::<StripeErrorEnvelope>(&body).ok();
        let payload = parsed.and_then(|env| env.error);
        return Err(StripeError::Api {
            status: status.as_u16(),
            error_type: payload.as_ref().and_then(|err| err.error_type.clone()),
            code: payload.as_ref().and_then(|err| err.code.clone()),
            message: payload
                .and_then(|err| err.message)
                .unwrap_or_else(|| body.clone()),
        });
    }

    let value = serde_json::from_str::<T>(&body)?;
    Ok(value)
}
