//! The queries behind selling through Stripe.
//!
//! Owns: the SQL of `billing_stripe` (`billing_customers`, `billing_events`, `billing_closed`,
//! `billing_cancellations`, `billing_entitlements`, bought credit in `ai_wallets`).
//! Not allowed: calling Stripe, or deciding what an event means.
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub(super) async fn customer(pg: &PgPool, account: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT customer_id FROM billing_customers WHERE account_id = $1")
        .bind(account)
        .fetch_optional(pg)
        .await
        .map(Option::flatten)
}

pub(super) async fn enqueue(tx: &mut PgConnection, target: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO billing_cancellations (target) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(target)
        .execute(tx)
        .await?;
    Ok(())
}

/// Lock the account's row against news of its payments, and against its deletion.
pub(super) async fn lock_for_close(tx: &mut PgConnection, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// The customer and subscription kept for an account, if it ever bought anything.
pub(super) async fn bought(
    tx: &mut PgConnection,
    account: Uuid,
) -> sqlx::Result<Option<(Option<String>, Option<String>)>> {
    sqlx::query_as(
        "SELECT customer_id, subscription_id FROM billing_customers WHERE account_id = $1",
    )
    .bind(account)
    .fetch_optional(&mut *tx)
    .await
}

pub(super) async fn note_closed(tx: &mut PgConnection, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO billing_closed (account_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Queued cancellations, those never tried first.
pub(super) async fn due(pg: &PgPool, limit: i64) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT target FROM billing_cancellations
         ORDER BY tried_at NULLS FIRST, created_at LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pg)
    .await
}

/// Drop a cancellation the provider confirmed, or note that it was tried.
pub(super) async fn tried(pg: &PgPool, target: &str, confirmed: bool) -> sqlx::Result<()> {
    let sql = if confirmed {
        "DELETE FROM billing_cancellations WHERE target = $1"
    } else {
        "UPDATE billing_cancellations SET tried_at = now() WHERE target = $1"
    };
    sqlx::query(sql).bind(target).execute(pg).await?;
    Ok(())
}

/// False when the event was applied before.
pub(super) async fn first_time(tx: &mut PgConnection, event: &str) -> sqlx::Result<bool> {
    let made = sqlx::query("INSERT INTO billing_events (id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(event)
        .execute(&mut *tx)
        .await?;
    Ok(made.rows_affected() == 1)
}

/// The account `id`, locked so that it is not deleted while its news is applied.
pub(super) async fn hold_account(tx: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM accounts WHERE id = $1 FOR KEY SHARE")
        .bind(id)
        .fetch_optional(tx)
        .await
}

pub(super) async fn is_closed(tx: &mut PgConnection, id: Option<Uuid>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM billing_closed WHERE account_id = $1)")
        .bind(id)
        .fetch_one(tx)
        .await
}

pub(super) async fn keep_customer(
    tx: &mut PgConnection,
    account: Uuid,
    customer: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO billing_customers (account_id, customer_id) VALUES ($1, $2)
         ON CONFLICT (account_id) DO UPDATE
             SET customer_id = coalesce($2, billing_customers.customer_id)",
    )
    .bind(account)
    .bind(customer)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub(super) async fn add_bought_credit(
    tx: &mut PgConnection,
    account: Uuid,
    micro: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO ai_wallets (account_id, period, bought_micro)
         VALUES ($1, date_trunc('month', now() AT TIME ZONE 'utc')::date, $2)
         ON CONFLICT (account_id) DO UPDATE
             SET bought_micro = ai_wallets.bought_micro + $2",
    )
    .bind(account)
    .bind(micro)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Who a Stripe customer is here.
pub(super) async fn owner_of(
    tx: &mut PgConnection,
    customer: Option<&str>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT account_id FROM billing_customers WHERE customer_id = $1")
        .bind(customer)
        .fetch_optional(&mut *tx)
        .await
}

/// The subscription in force and when its last news was, with the account's row locked.
pub(super) async fn lock_subscription(
    tx: &mut PgConnection,
    account: Uuid,
) -> sqlx::Result<(Option<String>, i64)> {
    sqlx::query("INSERT INTO billing_customers (account_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query_as(
        "SELECT subscription_id, event_at FROM billing_customers
         WHERE account_id = $1 FOR UPDATE",
    )
    .bind(account)
    .fetch_one(&mut *tx)
    .await
}

pub(super) async fn keep_subscription(
    tx: &mut PgConnection,
    account: Uuid,
    id: &str,
    at: i64,
    customer: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_customers
         SET subscription_id = $2, event_at = $3, customer_id = coalesce($4, customer_id)
         WHERE account_id = $1",
    )
    .bind(account)
    .bind(id)
    .bind(at)
    .bind(customer)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub(super) async fn grant_plan(
    tx: &mut PgConnection,
    account: Uuid,
    provider: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO billing_entitlements (account_id, provider, plan, agent_runs)
             VALUES ($1, $2, 'plan', true) ON CONFLICT (account_id) DO UPDATE
                 SET provider = $2, plan = 'plan', agent_runs = true, updated_at = now()",
    )
    .bind(account)
    .bind(provider)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub(super) async fn take_plan(
    tx: &mut PgConnection,
    account: Uuid,
    provider: &str,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM billing_entitlements WHERE account_id = $1 AND provider = $2")
        .bind(account)
        .bind(provider)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
