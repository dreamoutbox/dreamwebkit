use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::EventType;
use crate::StripeError;

#[derive(Deserialize)]
struct RawStripeEvent {
    id: String,
    #[serde(rename = "type")]
    event_type: String,
    data: RawStripeEventData,
}

#[derive(Deserialize)]
struct RawStripeEventData {
    object: Value,
}

/// Normalized Stripe webhook event passed to registered handlers.
#[derive(Debug, Clone, PartialEq)]
pub struct WebhookEvent {
    /// Stripe event ID (`evt_...`).
    pub id: String,
    /// Parsed event type enum.
    pub event_type: EventType,
    /// Checkout Session ID (`cs_...`), when present.
    pub session_id: Option<String>,
    /// PaymentIntent ID (`pi_...`) or Charge ID (`ch_...`), when present.
    pub payment_id: Option<String>,
    /// Stripe Customer ID (`cus_...`), when present.
    pub customer_id: Option<String>,
    /// Stripe Subscription ID (`sub_...`), when present.
    pub subscription_id: Option<String>,
    /// Caller-supplied `client_reference_id`, when present.
    pub client_reference_id: Option<String>,
    /// Normalized status string (`paid`, `succeeded`, `refunded`, `active`, etc.).
    pub status: Option<String>,
    /// Relevant amount in smallest currency unit, when present.
    pub amount_cents: Option<i64>,
    /// Three-letter ISO currency code, when present.
    pub currency: Option<String>,
    /// Key-value metadata extracted from `data.object.metadata`.
    pub metadata: BTreeMap<String, String>,
    /// Full unparsed `data.object` JSON payload for accessing additional Stripe fields.
    pub raw_object: Value,
}

impl WebhookEvent {
    /// Parses a verified raw Stripe webhook JSON payload into a [`WebhookEvent`].
    pub fn from_stripe_json(payload: &[u8]) -> Result<Self, StripeError> {
        let raw: RawStripeEvent = serde_json::from_slice(payload)?;
        let obj = raw.data.object;
        let object_kind = field_str(&obj, "object");
        let object_id = field_str(&obj, "id");

        let session_id = if object_kind.as_deref() == Some("checkout.session") {
            object_id.clone()
        } else {
            field_str(&obj, "checkout_session")
        };

        let payment_id = field_str(&obj, "payment_intent").or_else(|| {
            if matches!(
                object_kind.as_deref(),
                Some("payment_intent") | Some("charge")
            ) {
                object_id.clone()
            } else {
                None
            }
        });

        let subscription_id = if object_kind.as_deref() == Some("subscription") {
            object_id.clone()
        } else {
            field_str(&obj, "subscription")
        };

        let customer_id = if object_kind.as_deref() == Some("customer") {
            object_id
        } else {
            field_str(&obj, "customer")
        };

        let status = field_str(&obj, "payment_status").or_else(|| field_str(&obj, "status"));
        let amount_cents = field_i64(&obj, "amount_total")
            .or_else(|| field_i64(&obj, "amount_refunded"))
            .or_else(|| field_i64(&obj, "amount_paid"))
            .or_else(|| field_i64(&obj, "amount"));

        let metadata = extract_metadata(&obj);

        Ok(Self {
            id: raw.id,
            event_type: EventType::parse(&raw.event_type),
            session_id,
            payment_id,
            customer_id,
            subscription_id,
            client_reference_id: field_str(&obj, "client_reference_id"),
            status,
            amount_cents,
            currency: field_str(&obj, "currency"),
            metadata,
            raw_object: obj,
        })
    }
}

fn field_str(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn field_i64(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}

fn extract_metadata(value: &Value) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(meta) = value.get("metadata").and_then(Value::as_object) else {
        return map;
    };
    for (k, v) in meta {
        if let Some(s) = v.as_str() {
            map.insert(k.clone(), s.to_owned());
        } else {
            map.insert(k.clone(), v.to_string());
        }
    }
    map
}
