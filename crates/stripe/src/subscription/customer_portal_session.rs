use serde::{Deserialize, Serialize};

/// Response returned when creating a Stripe Customer Portal session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomerPortalSession {
    /// Portal session identifier (`bps_...`).
    pub id: String,
    /// Hosted Stripe Billing Portal URL.
    pub url: String,
}
