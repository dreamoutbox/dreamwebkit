/// Controls whether a subscription cancellation takes effect immediately or at period end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CancelMode {
    /// Immediately cancels the subscription (`DELETE /v1/subscriptions/{id}`).
    Immediate,
    /// Keeps access until the end of the current billing period (`cancel_at_period_end=true`).
    AtPeriodEnd,
}
