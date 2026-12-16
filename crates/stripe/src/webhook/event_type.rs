use std::fmt;
use std::str::FromStr;

/// Stripe webhook event types supported by [`crate::WebhookDispatcher`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EventType {
    /// `checkout.session.completed`
    CheckoutSessionCompleted,
    /// `charge.refunded`
    ChargeRefunded,
    /// `payment_intent.succeeded`
    PaymentIntentSucceeded,
    /// `payment_intent.payment_failed`
    PaymentIntentPaymentFailed,
    /// Any other Stripe event type string not explicitly enumerated.
    Other(String),
}

impl EventType {
    /// Returns the Stripe dot-delimited event type string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::CheckoutSessionCompleted => "checkout.session.completed",
            Self::ChargeRefunded => "charge.refunded",
            Self::PaymentIntentSucceeded => "payment_intent.succeeded",
            Self::PaymentIntentPaymentFailed => "payment_intent.payment_failed",
            Self::Other(raw) => raw.as_str(),
        }
    }

    /// Parses a Stripe event type string into an [`EventType`].
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        match raw {
            "checkout.session.completed" => Self::CheckoutSessionCompleted,
            "charge.refunded" => Self::ChargeRefunded,
            "payment_intent.succeeded" => Self::PaymentIntentSucceeded,
            "payment_intent.payment_failed" => Self::PaymentIntentPaymentFailed,
            other => Self::Other(other.to_owned()),
        }
    }
}

impl FromStr for EventType {
    type Err = std::convert::Infallible;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Ok(Self::parse(raw))
    }
}

impl fmt::Display for EventType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
