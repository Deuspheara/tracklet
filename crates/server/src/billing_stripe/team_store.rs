//! The queries behind a workspace's seats.
//!
//! Owns: the SQL of `billing_teams` and `billing_seats`. Not allowed: calling Stripe, or
//! deciding what an event means.
use super::reconcile::Kept;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// The workspace `id`, if it is here and not being deleted, kept so until the news is applied.
pub(super) async fn hold_workspace(tx: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT workspace_id FROM workspaces_index
         WHERE workspace_id = $1 AND deleting_at IS NULL FOR KEY SHARE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
}

/// Which workspace a Stripe customer pays for.
pub(super) async fn owner_of(
    tx: &mut PgConnection,
    customer: Option<&str>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT workspace_id FROM billing_teams WHERE customer_id = $1")
        .bind(customer)
        .fetch_optional(&mut *tx)
        .await
}

pub(super) async fn keep_customer(
    tx: &mut PgConnection,
    ws: Uuid,
    customer: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO billing_teams (workspace_id, customer_id) VALUES ($1, $2)
         ON CONFLICT (workspace_id) DO UPDATE
             SET customer_id = coalesce($2, billing_teams.customer_id)",
    )
    .bind(ws)
    .bind(customer)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The subscription in force and when its last news was, with the workspace's row locked.
pub(super) async fn lock(tx: &mut PgConnection, ws: Uuid) -> sqlx::Result<(Option<String>, i64)> {
    sqlx::query("INSERT INTO billing_teams (workspace_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(ws)
        .execute(&mut *tx)
        .await?;
    sqlx::query_as(
        "SELECT subscription_id, event_at FROM billing_teams WHERE workspace_id = $1 FOR UPDATE",
    )
    .bind(ws)
    .fetch_one(&mut *tx)
    .await
}

pub(super) struct News<'a> {
    pub subscription: &'a str,
    pub item: Option<&'a str>,
    pub at: i64,
    pub customer: Option<&'a str>,
    pub running: bool,
    pub payment_failed: bool,
}

pub(super) async fn keep_subscription(
    tx: &mut PgConnection,
    ws: Uuid,
    news: News<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_teams
         SET subscription_id = $2, item_id = coalesce($3, item_id), event_at = $4,
             customer_id = coalesce($5, customer_id), running = $6, payment_failed = $7
         WHERE workspace_id = $1",
    )
    .bind(ws)
    .bind(news.subscription)
    .bind(news.item)
    .bind(news.at)
    .bind(news.customer)
    .bind(news.running)
    .bind(news.payment_failed)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// A payment of the running `subscription` is due, as Stripe said at `at`: newer news wins.
pub(super) async fn keep_payment_failed(
    tx: &mut PgConnection,
    ws: Uuid,
    subscription: &str,
    at: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_teams SET payment_failed = true
         WHERE workspace_id = $1 AND subscription_id = $2 AND running AND event_at <= $3",
    )
    .bind(ws)
    .bind(subscription)
    .bind(at)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The number of seats Stripe says the subscription has. It says nothing of what was paid.
pub(super) async fn keep_quantity<'c>(
    db: impl sqlx::PgExecutor<'c>,
    ws: Uuid,
    quantity: i32,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE billing_teams SET quantity = $2 WHERE workspace_id = $1")
        .bind(ws)
        .bind(quantity)
        .execute(db)
        .await?;
    Ok(())
}

/// A charge for going to `seats` within `subscription`'s paid period went through. Seats beyond
/// what the period was paid for add their share of the allowance for what is left of it. `until`:
/// the end of the period the charge was for, where the news of it names one.
pub(super) async fn pay_for<'c>(
    db: impl sqlx::PgExecutor<'c>,
    ws: Uuid,
    subscription: &str,
    seats: i32,
    until: Option<i64>,
    monthly_micro: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_teams
         SET pool_micro = pool_micro + CASE WHEN period_end > period_start
                 THEN trunc(($3 - paid_seats)::numeric * $5
                      * greatest(least(period_end - extract(epoch FROM now())::bigint,
                                       period_end - period_start), 0)
                      / (period_end - period_start))::bigint
                 ELSE 0 END,
             paid_seats = $3
         WHERE workspace_id = $1 AND period_sub = $2 AND $3 > paid_seats
             AND ($4::bigint IS NULL OR period_end = $4)",
    )
    .bind(ws)
    .bind(subscription)
    .bind(seats)
    .bind(until)
    .bind(monthly_micro)
    .execute(db)
    .await?;
    Ok(())
}

/// A paid invoice opened a period for `seats` seats of `subscription`. It never replaces one
/// that starts later: an old invoice may arrive late, another subscription's included.
pub(super) async fn open_period(
    tx: &mut PgConnection,
    ws: Uuid,
    subscription: &str,
    (start, end): (i64, i64),
    seats: i32,
    monthly_micro: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_teams
         SET period_sub = $2, period_start = $3, period_end = $4, paid_seats = $5,
             pool_micro = $5::bigint * $6, spent_micro = 0,
             quantity = CASE WHEN quantity = 0 THEN $5 ELSE quantity END
         WHERE workspace_id = $1 AND (period_start IS NULL OR period_start < $3)",
    )
    .bind(ws)
    .bind(subscription)
    .bind(start)
    .bind(end)
    .bind(seats)
    .bind(monthly_micro)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct Team {
    pub customer_id: Option<String>,
    pub subscription_id: Option<String>,
    pub item_id: Option<String>,
    pub quantity: i32,
    pub paid_seats: i32,
    pub running: bool,
    pub payment_failed: bool,
    /// When the paid period ends, if the subscription in force has one.
    pub paid_until: Option<i64>,
    pub plan_session: Option<String>,
}

pub(super) async fn team(pg: &PgPool, ws: Uuid) -> sqlx::Result<Option<Team>> {
    sqlx::query_as(
        "SELECT customer_id, subscription_id, item_id, quantity, paid_seats, running,
             payment_failed,
             CASE WHEN period_sub = subscription_id THEN period_end END AS paid_until, plan_session
         FROM billing_teams WHERE workspace_id = $1",
    )
    .bind(ws)
    .fetch_optional(pg)
    .await
}

/// What is kept of the workspace's plan; `None` for a workspace that is not here.
pub(super) async fn kept(conn: &mut PgConnection, ws: Uuid) -> sqlx::Result<Option<Kept>> {
    sqlx::query_as(
        "SELECT t.subscription_id AS current, coalesce(t.running, false) AS access,
             concat_ws('|', t.customer_id, t.subscription_id, t.item_id, t.quantity, t.running,
                 t.payment_failed, t.period_sub, t.period_start, t.period_end, t.paid_seats,
                 t.pool_micro,
                 (SELECT string_agg(concat_ws(':', i.invoice, i.period_start, i.payment), ','
                          ORDER BY i.invoice)
                  FROM billing_invoices i WHERE i.subscription = t.subscription_id)) AS state
         FROM workspaces_index w
         LEFT JOIN billing_teams t ON t.workspace_id = w.workspace_id
         WHERE w.workspace_id = $1 AND w.deleting_at IS NULL",
    )
    .bind(ws)
    .fetch_optional(conn)
    .await
}

/// Who holds a seat, the oldest first.
pub(super) async fn holders(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT account_id FROM billing_seats WHERE workspace_id = $1
             AND holds_role(workspace_id, account_id)
         ORDER BY given_at, account_id",
    )
    .bind(ws)
    .fetch_all(pg)
    .await
}

/// What came of giving a seat.
pub enum Given {
    Yes,
    /// Not a person who is a member of the workspace.
    NotAMember,
    NoPlan,
    NoFreeSeat,
}

pub(super) async fn give(pg: &PgPool, ws: Uuid, account: Uuid) -> sqlx::Result<Given> {
    let mut tx = pg.begin().await?;
    // Seats of one workspace are given one by one.
    let team: Option<(bool, i32)> = sqlx::query_as(
        "SELECT running, quantity FROM billing_teams WHERE workspace_id = $1 FOR UPDATE",
    )
    .bind(ws)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((true, quantity)) = team else {
        return Ok(Given::NoPlan);
    };
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE id = $2 AND kind = 0) AND holds_role($1, $2)",
    )
    .bind(ws)
    .bind(account)
    .fetch_one(&mut *tx)
    .await?;
    if !member {
        return Ok(Given::NotAMember);
    }
    let others: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM billing_seats WHERE workspace_id = $1 AND account_id <> $2",
    )
    .bind(ws)
    .bind(account)
    .fetch_one(&mut *tx)
    .await?;
    if others >= i64::from(quantity) {
        return Ok(Given::NoFreeSeat);
    }
    sqlx::query(
        "INSERT INTO billing_seats (workspace_id, account_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(ws)
    .bind(account)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Given::Yes)
}

/// When the seat that gives `account` the plan now was given (Unix seconds).
pub(super) async fn seated_since(pg: &PgPool, account: Uuid) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "SELECT floor(extract(epoch FROM given_at))::bigint FROM billing_seats
         WHERE account_id = $1 AND workspace_id = billing_team_of($1)",
    )
    .bind(account)
    .fetch_optional(pg)
    .await
}

pub(super) async fn take(pg: &PgPool, ws: Uuid, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM billing_seats WHERE workspace_id = $1 AND account_id = $2")
        .bind(ws)
        .bind(account)
        .execute(pg)
        .await?;
    Ok(())
}

/// Take the one place to open a payment page or change the seats. A claim left behind lapses.
pub(super) async fn claim(pg: &PgPool, ws: Uuid) -> sqlx::Result<bool> {
    let claimed = sqlx::query(
        "INSERT INTO billing_teams (workspace_id, opening) VALUES ($1, now())
         ON CONFLICT (workspace_id) DO UPDATE SET opening = now()
         WHERE billing_teams.opening IS NULL
            OR billing_teams.opening < now() - interval '2 minutes'",
    )
    .bind(ws)
    .execute(pg)
    .await?;
    Ok(claimed.rows_affected() == 1)
}

pub(super) async fn release(pg: &PgPool, ws: Uuid, session: Option<&str>) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE billing_teams SET opening = NULL, plan_session = coalesce($2, plan_session)
         WHERE workspace_id = $1",
    )
    .bind(ws)
    .bind(session)
    .execute(pg)
    .await?;
    Ok(())
}

/// The customer and subscription of a workspace that is going, its row locked.
pub(super) async fn closing(
    tx: &mut PgConnection,
    ws: Uuid,
) -> sqlx::Result<Option<(Option<String>, Option<String>)>> {
    sqlx::query_as(
        "SELECT customer_id, subscription_id FROM billing_teams
         WHERE workspace_id = $1 FOR UPDATE",
    )
    .bind(ws)
    .fetch_optional(&mut *tx)
    .await
}
