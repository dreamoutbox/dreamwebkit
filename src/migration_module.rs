/// Modules with database migrations managed by `dreamwebkit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MigrationModule {
    /// Core user, session, and password-reset tables.
    #[cfg(feature = "user")]
    User,

    /// Stripe subscription tracking table.
    #[cfg(feature = "subscription")]
    Subscription,
}
