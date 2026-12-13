//! The queries behind selling through Stripe.
//!
//! Owns: the SQL of `billing_stripe` (`billing_customers`, `billing_events`, `billing_closed`,
//! `billing_cancellations`, `billing_entitlements`, `billing_payments`, `billing_invoices`,
//! bought credit in `ai_wallets`), and reading an an account's email and workspace addresses.
//! Not allowed: calling Stripe, or deciding what an event means.
use super::reconcile::Kept;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub(super) async fn customer(pg: &PgPool, account: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT customer_id FROM billing_customers WHERE account_id = $1")
        .bind(account)
        .fetch_optional(pg)
        .await
        .map(Option::flatten)
}

pub(super) async fn email(pg: &PgPool, account: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT email FROM accounts WHERE id = $1")
        .bind(account)
        .fetch_optional(pg)
        .await
}

/// The address name of the workspace `preferred` if `account` is in it, else of their first.
pub(super) async fn slug(
    pg: &PgPool,
    account: Uuid,
    preferred: Option<Uuid>,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT w.slug FROM workspaces_index w
         JOIN workspace_members m ON m.workspace_id = w.workspace_id
         WHERE m.account_id = $1 AND w.deleting_at IS NULL AND holds_role(w.workspace_id, $1)
         ORDER BY w.workspace_id = $2 DESC NULLS LAST, w.name LIMIT 1",
    )
    .bind(account)
    .bind(preferred)
    .fetch_optional(pg)
    .await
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
        "SELECT customer_id, subscription_id FROM billing_customers
         WHERE account_id = $1 AND (customer_id IS NOT NULL OR subscription_id IS NOT NULL)",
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
    running: bool,
    outside_eu: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_customers
         SET subscription_id = $2, event_at = $3, customer_id = coalesce($4, customer_id),
             running = $5, outside_eu = $6
         WHERE account_id = $1",
    )
    .bind(account)
    .bind(id)
    .bind(at)
    .bind(customer)
    .bind(running)
    .bind(outside_eu)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Whether the account's running subscription was bought as a buyer outside the EU.
pub(super) async fn bought_outside_eu(pg: &PgPool, account: Uuid) -> sqlx::Result<bool> {
    let found = sqlx::query_scalar(
        "SELECT running AND outside_eu FROM billing_customers WHERE account_id = $1",
    )
    .bind(account)
    .fetch_optional(pg)
    .await?;
    Ok(found.unwrap_or(false))
}

pub(super) async fn keep_invoice(
    tx: &mut PgConnection,
    invoice: &str,
    account: Option<Uuid>,
    subscription: &str,
    period_start: Option<i64>,
    payment: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO billing_invoices (invoice, account_id, subscription, period_start, payment)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (invoice) DO UPDATE SET account_id = $2, subscription = $3,
             period_start = coalesce($4, billing_invoices.period_start),
             payment = coalesce($5, billing_invoices.payment)",
    )
    .bind(invoice)
    .bind(account)
    .bind(subscription)
    .bind(period_start)
    .bind(payment)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Keep which payment paid an invoice, and give the invoice's account if it is known yet.
pub(super) async fn keep_invoice_payment(
    tx: &mut PgConnection,
    invoice: &str,
    payment: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO billing_invoices (invoice, payment) VALUES ($1, $2)
         ON CONFLICT (invoice) DO UPDATE SET payment = $2
         RETURNING account_id",
    )
    .bind(invoice)
    .bind(payment)
    .fetch_one(&mut *tx)
    .await
}

/// The account whose invoice `payment` paid.
pub(super) async fn invoiced(tx: &mut PgConnection, payment: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT account_id FROM billing_invoices
         WHERE payment = $1 AND account_id IS NOT NULL LIMIT 1",
    )
    .bind(payment)
    .fetch_optional(&mut *tx)
    .await
}

/// The subscription whose invoice `payment` paid.
pub(super) async fn invoiced_subscription(
    tx: &mut PgConnection,
    payment: &str,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT subscription FROM billing_invoices
         WHERE payment = $1 AND subscription IS NOT NULL LIMIT 1",
    )
    .bind(payment)
    .fetch_optional(&mut *tx)
    .await
}

/// Whether the account's subscription runs, has a paid period, and no payment of it was taken
/// back by a chargeback since that period began.
pub(super) async fn entitled(tx: &mut PgConnection, account: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT c.running AND paid.since IS NOT NULL AND NOT EXISTS(
             SELECT 1 FROM billing_invoices i JOIN billing_payments p ON p.payment = i.payment
             WHERE i.account_id = c.account_id AND i.subscription = c.subscription_id
               AND p.disputed AND p.disputed_at >= paid.since)
         FROM billing_customers c CROSS JOIN LATERAL (
             SELECT max(period_start) AS since FROM billing_invoices
             WHERE account_id = c.account_id AND subscription = c.subscription_id) paid
         WHERE c.account_id = $1",
    )
    .bind(account)
    .fetch_optional(&mut *tx)
    .await
    .map(|found: Option<Option<bool>>| found.flatten() == Some(true))
}

/// What is kept of the account's plan; `None` for an account that is not here.
pub(super) async fn kept(
    conn: &mut PgConnection,
    account: Uuid,
    provider: &str,
) -> sqlx::Result<Option<Kept>> {
    sqlx::query_as(
        "SELECT c.subscription_id AS current, e.account_id IS NOT NULL AS access,
             concat_ws('|', c.customer_id, c.subscription_id, c.running,
                 e.account_id IS NOT NULL,
                 (SELECT string_agg(concat_ws(':', i.invoice, i.period_start, i.payment), ','
                          ORDER BY i.invoice)
                  FROM billing_invoices i
                  WHERE i.account_id = a.id AND i.subscription = c.subscription_id)) AS state
         FROM accounts a
         LEFT JOIN billing_customers c ON c.account_id = a.id
         LEFT JOIN billing_entitlements e ON e.account_id = a.id AND e.provider = $2
         WHERE a.id = $1",
    )
    .bind(account)
    .bind(provider)
    .fetch_optional(conn)
    .await
}

/// Whether the payment's credit was added.
pub(super) async fn granted(conn: &mut PgConnection, payment: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM billing_payments WHERE payment = $1 AND granted_micro > 0)",
    )
    .bind(payment)
    .fetch_one(conn)
    .await
}

pub(super) async fn invoice_has_payment(pg: &PgPool, invoice: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM billing_invoices
                       WHERE invoice = $1 AND payment IS NOT NULL)",
    )
    .bind(invoice)
    .fetch_one(pg)
    .await
}

/// When the first paid period of the account's subscription began (Unix seconds), while it
/// gives the plan.
pub(super) async fn own_since(
    pg: &PgPool,
    account: Uuid,
    provider: &str,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "SELECT min(i.period_start)
         FROM billing_entitlements e
         JOIN billing_customers c ON c.account_id = e.account_id
         JOIN billing_invoices i
             ON i.account_id = c.account_id AND i.subscription = c.subscription_id
         WHERE e.account_id = $1 AND e.provider = $2 AND e.agent_runs",
    )
    .bind(account)
    .bind(provider)
    .fetch_one(pg)
    .await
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

/// Take the one place to open a payment page for `account`. A claim left behind lapses.
pub(super) async fn claim_checkout(pg: &PgPool, account: Uuid) -> sqlx::Result<bool> {
    let claimed = sqlx::query(
        "INSERT INTO billing_customers (account_id, opening) VALUES ($1, now())
         ON CONFLICT (account_id) DO UPDATE SET opening = now()
         WHERE billing_customers.opening IS NULL
            OR billing_customers.opening < now() - interval '2 minutes'",
    )
    .bind(account)
    .execute(pg)
    .await?;
    Ok(claimed.rows_affected() == 1)
}

/// Give the place back, with the page that was opened if one was.
pub(super) async fn release_checkout(
    pg: &PgPool,
    account: Uuid,
    session: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_customers
         SET opening = NULL, plan_session = coalesce($2, plan_session) WHERE account_id = $1",
    )
    .bind(account)
    .bind(session)
    .execute(pg)
    .await?;
    Ok(())
}

/// The customer, subscription and last plan page kept for an account.
pub(super) async fn at_stripe(
    pg: &PgPool,
    account: Uuid,
) -> sqlx::Result<(Option<String>, Option<String>, Option<String>)> {
    sqlx::query_as(
        "SELECT customer_id, subscription_id, plan_session FROM billing_customers
         WHERE account_id = $1",
    )
    .bind(account)
    .fetch_one(pg)
    .await
}

/// Keep what a payment gave. False when it was kept before.
pub(super) async fn grant_payment(
    tx: &mut PgConnection,
    payment: &str,
    account: Uuid,
    micro: i64,
) -> sqlx::Result<bool> {
    let made = sqlx::query(
        "INSERT INTO billing_payments (payment, account_id, granted_micro) VALUES ($1, $2, $3)
         ON CONFLICT (payment) DO UPDATE SET account_id = $2, granted_micro = $3
         WHERE billing_payments.granted_micro = 0",
    )
    .bind(payment)
    .bind(account)
    .bind(micro)
    .execute(&mut *tx)
    .await?;
    Ok(made.rows_affected() == 1)
}

/// Stripe states what was refunded so far, so an older statement never lowers it.
pub(super) async fn keep_refund(
    tx: &mut PgConnection,
    payment: &str,
    ppm: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO billing_payments (payment, refunded_ppm) VALUES ($1, $2)
         ON CONFLICT (payment) DO UPDATE
             SET refunded_ppm = greatest(billing_payments.refunded_ppm, $2)",
    )
    .bind(payment)
    .bind(ppm)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

pub(super) async fn keep_dispute(
    tx: &mut PgConnection,
    payment: &str,
    disputed: bool,
    at: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO billing_payments (payment, disputed, disputed_at) VALUES ($1, $2, $3)
         ON CONFLICT (payment) DO UPDATE SET disputed = $2, disputed_at = $3
         WHERE billing_payments.disputed_at <= $3",
    )
    .bind(payment)
    .bind(disputed)
    .bind(at)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct Payment {
    pub account_id: Option<Uuid>,
    pub granted_micro: i64,
    pub refunded_ppm: i64,
    pub disputed: bool,
    pub due_micro: i64,
    pub taken_micro: i64,
}

/// The payment, locked after its account, as the account's deletion does.
pub(super) async fn lock_payment(
    tx: &mut PgConnection,
    payment: &str,
) -> sqlx::Result<Option<Payment>> {
    sqlx::query(
        "SELECT a.id FROM accounts a JOIN billing_payments p ON p.account_id = a.id
         WHERE p.payment = $1 FOR KEY SHARE OF a",
    )
    .bind(payment)
    .execute(&mut *tx)
    .await?;
    sqlx::query_as(
        "SELECT account_id, granted_micro, refunded_ppm, disputed, due_micro, taken_micro
         FROM billing_payments WHERE payment = $1 FOR UPDATE",
    )
    .bind(payment)
    .fetch_optional(&mut *tx)
    .await
}

/// The bought credit of an account, locked against spending.
pub(super) async fn bought_left(tx: &mut PgConnection, account: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT bought_micro FROM ai_wallets WHERE account_id = $1 FOR UPDATE")
        .bind(account)
        .fetch_optional(&mut *tx)
        .await
        .map(Option::unwrap_or_default)
}

pub(super) async fn keep_settled(
    tx: &mut PgConnection,
    payment: &str,
    due: i64,
    taken: i64,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE billing_payments SET due_micro = $2, taken_micro = $3 WHERE payment = $1")
        .bind(payment)
        .bind(due)
        .bind(taken)
        .execute(&mut *tx)
        .await?;
    Ok(())
}
