use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};

use crate::StripeError;
use crate::subscription::{
    SubscriptionRecord, SubscriptionRepository, SubscriptionStatus, UpsertSubscription,
};

/// PostgreSQL-backed [`SubscriptionRepository`] operating on the `subscriptions` table.
#[derive(Debug, Clone)]
pub struct PgSubscriptionRepository {
    pool: PgPool,
}

impl PgSubscriptionRepository {
    /// Creates a new [`PgSubscriptionRepository`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SubscriptionRepository for PgSubscriptionRepository {
    async fn upsert(&self, input: &UpsertSubscription) -> Result<SubscriptionRecord, StripeError> {
        let row = sqlx::query(
            "INSERT INTO subscriptions (
                 user_id,
                 stripe_customer_id,
                 stripe_subscription_id,
                 stripe_price_id,
                 status,
                 cancel_at_period_end,
                 current_period_end
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (stripe_subscription_id) DO UPDATE SET
                 stripe_customer_id = EXCLUDED.stripe_customer_id,
                 stripe_price_id = COALESCE(EXCLUDED.stripe_price_id, subscriptions.stripe_price_id),
                 status = EXCLUDED.status,
                 cancel_at_period_end = EXCLUDED.cancel_at_period_end,
                 current_period_end = COALESCE(EXCLUDED.current_period_end, subscriptions.current_period_end),
                 updated_at = NOW()
             RETURNING id, user_id, stripe_customer_id, stripe_subscription_id, stripe_price_id,
                       status, cancel_at_period_end, current_period_end, created_at, updated_at",
        )
        .bind(input.user_id)
        .bind(&input.stripe_customer_id)
        .bind(&input.stripe_subscription_id)
        .bind(&input.stripe_price_id)
        .bind(input.status.as_str())
        .bind(input.cancel_at_period_end)
        .bind(input.current_period_end)
        .fetch_one(&self.pool)
        .await?;

        record_from_row(&row)
    }

    async fn find_by_stripe_id(
        &self,
        stripe_subscription_id: &str,
    ) -> Result<Option<SubscriptionRecord>, StripeError> {
        let row = sqlx::query(
            "SELECT id, user_id, stripe_customer_id, stripe_subscription_id, stripe_price_id,
                    status, cancel_at_period_end, current_period_end, created_at, updated_at
             FROM subscriptions
             WHERE stripe_subscription_id = $1",
        )
        .bind(stripe_subscription_id)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(record_from_row).transpose()
    }

    async fn find_by_user_id(&self, user_id: i64) -> Result<Vec<SubscriptionRecord>, StripeError> {
        let rows = sqlx::query(
            "SELECT id, user_id, stripe_customer_id, stripe_subscription_id, stripe_price_id,
                    status, cancel_at_period_end, current_period_end, created_at, updated_at
             FROM subscriptions
             WHERE user_id = $1
             ORDER BY id ASC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        rows.iter().map(record_from_row).collect()
    }

    async fn update_status_by_stripe_id(
        &self,
        stripe_subscription_id: &str,
        status: SubscriptionStatus,
    ) -> Result<Option<SubscriptionRecord>, StripeError> {
        let row = sqlx::query(
            "UPDATE subscriptions
             SET status = $1, updated_at = NOW()
             WHERE stripe_subscription_id = $2
             RETURNING id, user_id, stripe_customer_id, stripe_subscription_id, stripe_price_id,
                       status, cancel_at_period_end, current_period_end, created_at, updated_at",
        )
        .bind(status.as_str())
        .bind(stripe_subscription_id)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(record_from_row).transpose()
    }
}

fn record_from_row(row: &PgRow) -> Result<SubscriptionRecord, StripeError> {
    let raw_status: String = row.try_get("status")?;
    let status = SubscriptionStatus::parse(&raw_status)?;
    let current_period_end: Option<DateTime<Utc>> = row.try_get("current_period_end")?;

    Ok(SubscriptionRecord {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        stripe_customer_id: row.try_get("stripe_customer_id")?,
        stripe_subscription_id: row.try_get("stripe_subscription_id")?,
        stripe_price_id: row.try_get("stripe_price_id")?,
        status,
        cancel_at_period_end: row.try_get("cancel_at_period_end")?,
        current_period_end,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}
