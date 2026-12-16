use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::subscription::{
    CancelMode, ChangePlanRequest, CustomerPortalRequest, CustomerPortalSession,
    StripeSubscription, SubscriptionCheckoutRequest, SubscriptionRecord, SubscriptionRepository,
    SubscriptionStatus, UpsertSubscription,
};
use crate::{CheckoutSessionResponse, EventType, StripeError, StripeService, WebhookEvent};

/// High-level service for Stripe Billing subscriptions and Customer Portal sessions.
#[derive(Debug, Clone)]
pub struct SubscriptionService {
    stripe: StripeService,
}

impl SubscriptionService {
    /// Creates a [`SubscriptionService`] backed by an existing [`StripeService`].
    #[must_use]
    pub fn new(stripe: StripeService) -> Self {
        Self { stripe }
    }

    /// Returns a reference to the underlying [`StripeService`].
    #[must_use]
    pub fn stripe(&self) -> &StripeService {
        &self.stripe
    }

    /// Creates a Stripe Checkout Session in `subscription` mode (`POST /v1/checkout/sessions`).
    pub async fn create_checkout_session(
        &self,
        request: &SubscriptionCheckoutRequest,
    ) -> Result<CheckoutSessionResponse, StripeError> {
        if request.price_id.trim().is_empty() {
            return Err(StripeError::InvalidRequest(
                "price_id must not be empty".to_owned(),
            ));
        }
        if request.success_url.trim().is_empty() || request.cancel_url.trim().is_empty() {
            return Err(StripeError::InvalidRequest(
                "success_url and cancel_url must not be empty".to_owned(),
            ));
        }

        let quantity = if request.quantity == 0 {
            1
        } else {
            request.quantity
        };

        let mut form: Vec<(String, String)> = vec![
            ("mode".to_owned(), "subscription".to_owned()),
            ("success_url".to_owned(), request.success_url.clone()),
            ("cancel_url".to_owned(), request.cancel_url.clone()),
            ("line_items[0][price]".to_owned(), request.price_id.clone()),
            ("line_items[0][quantity]".to_owned(), quantity.to_string()),
        ];

        if let Some(reference) = &request.client_reference_id
            && !reference.is_empty()
        {
            form.push(("client_reference_id".to_owned(), reference.clone()));
        }
        if let Some(customer_id) = &request.customer_id
            && !customer_id.is_empty()
        {
            form.push(("customer".to_owned(), customer_id.clone()));
        } else if let Some(email) = &request.customer_email
            && !email.is_empty()
        {
            form.push(("customer_email".to_owned(), email.clone()));
        }
        if let Some(trial_days) = request.trial_period_days
            && trial_days > 0
        {
            form.push((
                "subscription_data[trial_period_days]".to_owned(),
                trial_days.to_string(),
            ));
        }
        for (key, value) in &request.metadata {
            form.push((format!("metadata[{key}]"), value.clone()));
            form.push((format!("subscription_data[metadata][{key}]"), value.clone()));
        }

        let response: CheckoutSessionResponse = self
            .stripe
            .post_form(
                "/v1/checkout/sessions",
                &form,
                request.idempotency_key.as_deref(),
            )
            .await?;

        tracing::info!(
            session_id = %response.id,
            price_id = %request.price_id,
            "created stripe subscription checkout session"
        );
        Ok(response)
    }

    /// Creates a Stripe Billing Customer Portal session (`POST /v1/billing_portal/sessions`).
    pub async fn create_customer_portal_session(
        &self,
        request: &CustomerPortalRequest,
    ) -> Result<CustomerPortalSession, StripeError> {
        if request.customer_id.trim().is_empty() {
            return Err(StripeError::InvalidRequest(
                "customer_id must not be empty".to_owned(),
            ));
        }
        if request.return_url.trim().is_empty() {
            return Err(StripeError::InvalidRequest(
                "return_url must not be empty".to_owned(),
            ));
        }

        let form = vec![
            ("customer".to_owned(), request.customer_id.clone()),
            ("return_url".to_owned(), request.return_url.clone()),
        ];

        self.stripe
            .post_form("/v1/billing_portal/sessions", &form, None)
            .await
    }

    /// Fetches a subscription from Stripe (`GET /v1/subscriptions/{id}`).
    pub async fn get_subscription(
        &self,
        subscription_id: &str,
    ) -> Result<StripeSubscription, StripeError> {
        validate_subscription_id(subscription_id)?;
        let path = format!("/v1/subscriptions/{subscription_id}");
        self.stripe.get(&path).await
    }

    /// Cancels a subscription either immediately or at the end of the current billing period.
    pub async fn cancel_subscription(
        &self,
        subscription_id: &str,
        mode: CancelMode,
    ) -> Result<StripeSubscription, StripeError> {
        validate_subscription_id(subscription_id)?;
        let path = format!("/v1/subscriptions/{subscription_id}");

        let updated = match mode {
            CancelMode::Immediate => self.stripe.delete(&path).await?,
            CancelMode::AtPeriodEnd => {
                let form = vec![("cancel_at_period_end".to_owned(), "true".to_owned())];
                self.stripe.post_form(&path, &form, None).await?
            }
        };

        tracing::info!(subscription_id, ?mode, "canceled stripe subscription");
        Ok(updated)
    }

    /// Switches an existing subscription's primary item to `new_price_id`.
    pub async fn change_plan(
        &self,
        request: &ChangePlanRequest,
    ) -> Result<StripeSubscription, StripeError> {
        validate_subscription_id(&request.subscription_id)?;
        if request.new_price_id.trim().is_empty() {
            return Err(StripeError::InvalidRequest(
                "new_price_id must not be empty".to_owned(),
            ));
        }

        let current = self.get_subscription(&request.subscription_id).await?;
        let Some(item_id) = current.first_item_id() else {
            return Err(StripeError::InvalidRequest(format!(
                "subscription '{}' has no items to update",
                request.subscription_id
            )));
        };

        let mut form = vec![
            ("items[0][id]".to_owned(), item_id.to_owned()),
            ("items[0][price]".to_owned(), request.new_price_id.clone()),
        ];
        if let Some(quantity) = request.quantity
            && quantity > 0
        {
            form.push(("items[0][quantity]".to_owned(), quantity.to_string()));
        }
        if let Some(proration) = &request.proration_behavior
            && !proration.is_empty()
        {
            form.push(("proration_behavior".to_owned(), proration.clone()));
        }

        let path = format!("/v1/subscriptions/{}", request.subscription_id);
        let updated: StripeSubscription = self.stripe.post_form(&path, &form, None).await?;
        tracing::info!(
            subscription_id = %request.subscription_id,
            new_price_id = %request.new_price_id,
            "changed stripe subscription plan"
        );
        Ok(updated)
    }
}

/// Synchronizes a verified subscription or invoice [`WebhookEvent`] into `repository`.
///
/// Handles `customer.subscription.{created,updated,deleted}` (upserting the full row) as well as
/// `invoice.paid` and `invoice.payment_failed` (updating the status of an existing subscription).
/// Returns `Ok(None)` for unrelated event types or invoice events with no local match.
pub async fn sync_webhook_event<R: SubscriptionRepository>(
    repository: &R,
    event: &WebhookEvent,
    fallback_user_id: Option<i64>,
) -> Result<Option<SubscriptionRecord>, StripeError> {
    match &event.event_type {
        EventType::CustomerSubscriptionCreated
        | EventType::CustomerSubscriptionUpdated
        | EventType::CustomerSubscriptionDeleted => {
            let record = sync_subscription_object(repository, event, fallback_user_id).await?;
            Ok(Some(record))
        }
        EventType::InvoicePaid => {
            let Some(sub_id) = event.subscription_id.as_deref() else {
                return Ok(None);
            };
            repository
                .update_status_by_stripe_id(sub_id, SubscriptionStatus::Active)
                .await
        }
        EventType::InvoicePaymentFailed => {
            let Some(sub_id) = event.subscription_id.as_deref() else {
                return Ok(None);
            };
            repository
                .update_status_by_stripe_id(sub_id, SubscriptionStatus::PastDue)
                .await
        }
        _ => Ok(None),
    }
}

async fn sync_subscription_object<R: SubscriptionRepository>(
    repository: &R,
    event: &WebhookEvent,
    fallback_user_id: Option<i64>,
) -> Result<SubscriptionRecord, StripeError> {
    let parsed: StripeSubscription = serde_json::from_value(event.raw_object.clone())?;

    let user_id = resolve_user_id(repository, event, &parsed.id, fallback_user_id).await?;
    let current_period_end = parsed
        .current_period_end
        .and_then(|secs| DateTime::<Utc>::from_timestamp(secs, 0));

    let status = if event.event_type == EventType::CustomerSubscriptionDeleted {
        SubscriptionStatus::Canceled
    } else {
        parsed.status
    };

    let price_id = parsed
        .first_price_id()
        .map(ToOwned::to_owned)
        .or_else(|| extract_price_id_fallback(&event.raw_object));

    let upsert = UpsertSubscription {
        user_id,
        stripe_customer_id: parsed.customer,
        stripe_subscription_id: parsed.id,
        stripe_price_id: price_id,
        status,
        cancel_at_period_end: parsed.cancel_at_period_end,
        current_period_end,
    };

    repository.upsert(&upsert).await
}

async fn resolve_user_id<R: SubscriptionRepository>(
    repository: &R,
    event: &WebhookEvent,
    stripe_subscription_id: &str,
    fallback_user_id: Option<i64>,
) -> Result<i64, StripeError> {
    if let Some(raw_id) = event.metadata.get("user_id")
        && let Ok(parsed) = raw_id.parse::<i64>()
    {
        return Ok(parsed);
    }

    if let Some(ref_id) = &event.client_reference_id
        && let Ok(parsed) = ref_id.parse::<i64>()
    {
        return Ok(parsed);
    }

    if let Some(user_id) = fallback_user_id {
        return Ok(user_id);
    }

    if let Some(existing) = repository.find_by_stripe_id(stripe_subscription_id).await? {
        return Ok(existing.user_id);
    }

    Err(StripeError::InvalidRequest(format!(
        "cannot determine user_id for subscription '{stripe_subscription_id}': \
         set metadata.user_id or pass fallback_user_id"
    )))
}

fn extract_price_id_fallback(raw: &Value) -> Option<String> {
    raw.get("plan")
        .and_then(|plan| plan.get("id"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn validate_subscription_id(subscription_id: &str) -> Result<(), StripeError> {
    if subscription_id.trim().is_empty() {
        return Err(StripeError::InvalidRequest(
            "subscription_id must not be empty".to_owned(),
        ));
    }
    Ok(())
}
