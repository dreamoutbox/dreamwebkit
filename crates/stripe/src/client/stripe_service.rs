use std::collections::BTreeMap;
use std::error::Error as StdError;
use std::fmt;
use std::future::Future;

use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::CheckoutSessionRequest;
use crate::CheckoutSessionResponse;
use crate::CreatePriceRequest;
use crate::CreateProductRequest;
use crate::DEFAULT_CURRENCY;
use crate::EventType;
use crate::ListPricesRequest;
use crate::ListProductsRequest;
use crate::RefundRequest;
use crate::RefundResponse;
use crate::StripeError;
use crate::StripeList;
use crate::StripePrice;
use crate::StripeProduct;
use crate::UpdatePriceRequest;
use crate::UpdateProductRequest;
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

        let currency = normalize_currency(&request.currency);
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
        push_metadata(&mut form, &request.metadata);

        let response: RefundResponse = self
            .post_form("/v1/refunds", &form, request.idempotency_key.as_deref())
            .await?;

        tracing::info!(refund_id = %response.id, payment_id, "created stripe refund");
        Ok(response)
    }

    /// Creates a Stripe Product (`POST /v1/products`).
    pub async fn create_product(
        &self,
        request: &CreateProductRequest,
    ) -> Result<StripeProduct, StripeError> {
        validate_non_empty("name", &request.name)?;

        let mut form: Vec<(String, String)> = vec![("name".to_owned(), request.name.clone())];
        if let Some(description) = &request.description
            && !description.is_empty()
        {
            form.push(("description".to_owned(), description.clone()));
        }
        if let Some(active) = request.active {
            form.push(("active".to_owned(), active.to_string()));
        }
        push_metadata(&mut form, &request.metadata);

        let response: StripeProduct = self
            .post_form("/v1/products", &form, request.idempotency_key.as_deref())
            .await?;

        tracing::info!(product_id = %response.id, "created stripe product");
        Ok(response)
    }

    /// Fetches a Stripe Product by ID (`GET /v1/products/{id}`).
    pub async fn get_product(&self, product_id: &str) -> Result<StripeProduct, StripeError> {
        validate_non_empty("product_id", product_id)?;
        let path = format!("/v1/products/{product_id}");
        self.get(&path).await
    }

    /// Lists Stripe Products (`GET /v1/products`).
    pub async fn list_products(
        &self,
        request: &ListProductsRequest,
    ) -> Result<StripeList<StripeProduct>, StripeError> {
        validate_list_limit(request.limit)?;

        let mut query: Vec<(String, String)> = Vec::new();
        if let Some(active) = request.active {
            query.push(("active".to_owned(), active.to_string()));
        }
        if let Some(limit) = request.limit {
            query.push(("limit".to_owned(), limit.to_string()));
        }
        if let Some(starting_after) = &request.starting_after
            && !starting_after.trim().is_empty()
        {
            query.push(("starting_after".to_owned(), starting_after.clone()));
        }

        self.get_with_query("/v1/products", &query).await
    }

    /// Updates a Stripe Product (`POST /v1/products/{id}`).
    pub async fn update_product(
        &self,
        product_id: &str,
        request: &UpdateProductRequest,
    ) -> Result<StripeProduct, StripeError> {
        validate_non_empty("product_id", product_id)?;
        if let Some(name) = &request.name {
            validate_non_empty("name", name)?;
        }

        let mut form: Vec<(String, String)> = Vec::new();
        if let Some(name) = &request.name {
            form.push(("name".to_owned(), name.clone()));
        }
        if let Some(description) = &request.description {
            form.push(("description".to_owned(), description.clone()));
        }
        if let Some(active) = request.active {
            form.push(("active".to_owned(), active.to_string()));
        }
        push_metadata(&mut form, &request.metadata);

        let path = format!("/v1/products/{product_id}");
        let response: StripeProduct = self
            .post_form(&path, &form, request.idempotency_key.as_deref())
            .await?;

        tracing::info!(product_id = %response.id, "updated stripe product");
        Ok(response)
    }

    /// Archives a Stripe Product by setting `active=false` (`POST /v1/products/{id}`).
    pub async fn archive_product(&self, product_id: &str) -> Result<StripeProduct, StripeError> {
        self.update_product(
            product_id,
            &UpdateProductRequest {
                active: Some(false),
                ..UpdateProductRequest::default()
            },
        )
        .await
    }

    /// Creates a one-time or recurring Stripe Price (`POST /v1/prices`).
    pub async fn create_price(
        &self,
        request: &CreatePriceRequest,
    ) -> Result<StripePrice, StripeError> {
        validate_non_empty("product_id", &request.product_id)?;
        if request.unit_amount_cents < 0 {
            return Err(StripeError::InvalidRequest(
                "unit_amount_cents must be greater than or equal to zero".to_owned(),
            ));
        }
        if let Some(recurring) = request.recurring
            && recurring.interval_count == Some(0)
        {
            return Err(StripeError::InvalidRequest(
                "recurring.interval_count must be greater than zero".to_owned(),
            ));
        }

        let currency = normalize_currency(&request.currency);
        let mut form: Vec<(String, String)> = vec![
            ("product".to_owned(), request.product_id.clone()),
            ("currency".to_owned(), currency),
            (
                "unit_amount".to_owned(),
                request.unit_amount_cents.to_string(),
            ),
        ];

        if let Some(recurring) = request.recurring {
            form.push((
                "recurring[interval]".to_owned(),
                recurring.interval.as_str().to_owned(),
            ));
            if let Some(count) = recurring.interval_count {
                form.push(("recurring[interval_count]".to_owned(), count.to_string()));
            }
        }
        if let Some(nickname) = &request.nickname
            && !nickname.is_empty()
        {
            form.push(("nickname".to_owned(), nickname.clone()));
        }
        if let Some(lookup_key) = &request.lookup_key
            && !lookup_key.is_empty()
        {
            form.push(("lookup_key".to_owned(), lookup_key.clone()));
        }
        if let Some(active) = request.active {
            form.push(("active".to_owned(), active.to_string()));
        }
        push_metadata(&mut form, &request.metadata);

        let response: StripePrice = self
            .post_form("/v1/prices", &form, request.idempotency_key.as_deref())
            .await?;

        tracing::info!(
            price_id = %response.id,
            product_id = %request.product_id,
            "created stripe price"
        );
        Ok(response)
    }

    /// Fetches a Stripe Price by ID (`GET /v1/prices/{id}`).
    pub async fn get_price(&self, price_id: &str) -> Result<StripePrice, StripeError> {
        validate_non_empty("price_id", price_id)?;
        let path = format!("/v1/prices/{price_id}");
        self.get(&path).await
    }

    /// Lists Stripe Prices (`GET /v1/prices`).
    pub async fn list_prices(
        &self,
        request: &ListPricesRequest,
    ) -> Result<StripeList<StripePrice>, StripeError> {
        validate_list_limit(request.limit)?;

        let mut query: Vec<(String, String)> = Vec::new();
        if let Some(product_id) = &request.product_id
            && !product_id.trim().is_empty()
        {
            query.push(("product".to_owned(), product_id.clone()));
        }
        if let Some(active) = request.active {
            query.push(("active".to_owned(), active.to_string()));
        }
        if let Some(lookup_key) = &request.lookup_key
            && !lookup_key.trim().is_empty()
        {
            query.push(("lookup_keys[0]".to_owned(), lookup_key.clone()));
        }
        if let Some(limit) = request.limit {
            query.push(("limit".to_owned(), limit.to_string()));
        }
        if let Some(starting_after) = &request.starting_after
            && !starting_after.trim().is_empty()
        {
            query.push(("starting_after".to_owned(), starting_after.clone()));
        }

        self.get_with_query("/v1/prices", &query).await
    }

    /// Updates mutable fields on a Stripe Price (`POST /v1/prices/{id}`).
    pub async fn update_price(
        &self,
        price_id: &str,
        request: &UpdatePriceRequest,
    ) -> Result<StripePrice, StripeError> {
        validate_non_empty("price_id", price_id)?;

        let mut form: Vec<(String, String)> = Vec::new();
        if let Some(active) = request.active {
            form.push(("active".to_owned(), active.to_string()));
        }
        if let Some(nickname) = &request.nickname {
            form.push(("nickname".to_owned(), nickname.clone()));
        }
        if let Some(lookup_key) = &request.lookup_key {
            form.push(("lookup_key".to_owned(), lookup_key.clone()));
        }
        push_metadata(&mut form, &request.metadata);

        let path = format!("/v1/prices/{price_id}");
        let response: StripePrice = self
            .post_form(&path, &form, request.idempotency_key.as_deref())
            .await?;

        tracing::info!(price_id = %response.id, "updated stripe price");
        Ok(response)
    }

    /// Archives a Stripe Price by setting `active=false` (`POST /v1/prices/{id}`).
    pub async fn archive_price(&self, price_id: &str) -> Result<StripePrice, StripeError> {
        self.update_price(
            price_id,
            &UpdatePriceRequest {
                active: Some(false),
                ..UpdatePriceRequest::default()
            },
        )
        .await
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

    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, StripeError> {
        self.get_with_query(path, &[]).await
    }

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

fn validate_non_empty(field: &str, value: &str) -> Result<(), StripeError> {
    if value.trim().is_empty() {
        return Err(StripeError::InvalidRequest(format!(
            "{field} must not be empty"
        )));
    }
    Ok(())
}

fn validate_list_limit(limit: Option<u8>) -> Result<(), StripeError> {
    if let Some(value) = limit
        && !(1..=100).contains(&value)
    {
        return Err(StripeError::InvalidRequest(format!(
            "limit must be between 1 and 100, got {value}"
        )));
    }
    Ok(())
}

fn normalize_currency(currency: &str) -> String {
    if currency.trim().is_empty() {
        DEFAULT_CURRENCY.to_owned()
    } else {
        currency.trim().to_ascii_lowercase()
    }
}

fn push_metadata(form: &mut Vec<(String, String)>, metadata: &BTreeMap<String, String>) {
    for (key, value) in metadata {
        form.push((format!("metadata[{key}]"), value.clone()));
    }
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
