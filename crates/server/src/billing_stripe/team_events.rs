//! What Stripe's events mean for a workspace's seats. `webhook` sends here what names a
//! workspace, or a workspace's customer.
//!
//! Owns: `of`, `checked_out`, `subscription`, `invoice_paid`. Depends on: `team_store`. Not
//! allowed: SQL.
use super::team_store::{self as store, News};
use super::{queue, store as own};
use crate::billing::{MICRO_PER_CREDIT, Quotas};
use serde_json::Value as J;
use sqlx::PgConnection;
use uuid::Uuid;

/// The workspace an object is about: the one its metadata names, else its customer's.
pub(super) async fn of(
    tx: &mut PgConnection,
    metadata: &J,
    customer: &J,
) -> sqlx::Result<Option<Uuid>> {
    let named = metadata["workspace_id"]
        .as_str()
        .and_then(|id| Uuid::parse_str(id).ok());
    match named {
        Some(named) => Ok(Some(named)),
        None => store::owner_of(tx, customer.as_str()).await,
    }
}

/// A finished checkout: remember the workspace's customer.
pub(super) async fn checked_out(tx: &mut PgConnection, ws: Uuid, session: &J) -> sqlx::Result<()> {
    if store::hold_workspace(tx, ws).await?.is_some() {
        return store::keep_customer(tx, ws, session["customer"].as_str()).await;
    }
    // Paid after the workspace was deleted.
    if own::is_closed(tx, Some(ws)).await? {
        queue(tx, session["customer"].as_str()).await?;
        queue(tx, session["subscription"].as_str()).await?;
    }
    Ok(())
}

/// News of a workspace's subscription: whether it runs, and with how many seats.
pub(super) async fn subscription(
    tx: &mut PgConnection,
    q: &Quotas,
    kind: &str,
    at: i64,
    ws: Uuid,
    sub: &J,
) -> sqlx::Result<()> {
    let Some(id) = sub["id"].as_str() else {
        return Ok(());
    };
    let deleted = kind == "customer.subscription.deleted";
    if store::hold_workspace(tx, ws).await?.is_none() {
        let over = deleted
            || matches!(
                sub["status"].as_str(),
                Some("canceled" | "incomplete_expired")
            );
        if !over && own::is_closed(tx, Some(ws)).await? {
            queue(tx, sub["customer"].as_str()).await?;
            queue(tx, Some(id)).await?;
        }
        return Ok(());
    }
    let (current, newest) = store::lock(tx, ws).await?;
    let item = &sub["items"]["data"][0];
    let price = &item["price"];
    let running = !deleted && matches!(sub["status"].as_str(), Some("active" | "trialing"));
    let priced = price["currency"] == "eur"
        && price["unit_amount"]
            .as_i64()
            .is_some_and(|amount| amount >= q.plan_price_cents);
    if running && !priced {
        tracing::warn!(
            subscription = id,
            "a team subscription runs at another price or currency: it gives no seats"
        );
    }
    // As for a person's own subscription (`webhook::subscription`).
    let stale = at < newest || (at == newest && kind == "customer.subscription.created");
    let other = !(running && priced) && current.is_some_and(|current| current != id);
    if stale || other {
        return Ok(());
    }
    let news = News {
        subscription: id,
        item: item["id"].as_str(),
        at,
        customer: sub["customer"].as_str(),
        running: running && priced,
        payment_failed: !deleted && matches!(sub["status"].as_str(), Some("past_due" | "unpaid")),
    };
    store::keep_subscription(tx, ws, news).await?;
    match item["quantity"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
    {
        Some(quantity) if !deleted => store::keep_quantity(&mut *tx, ws, quantity).await,
        _ => Ok(()),
    }
}

/// A paid invoice of a workspace's subscription. One for a first or a next period opens it; one
/// for a change within a period pays for the seats added.
pub(super) async fn invoice_paid(
    tx: &mut PgConnection,
    q: &Quotas,
    ws: Uuid,
    subscription: &str,
    invoice: &J,
) -> sqlx::Result<()> {
    let customer = invoice["customer"].as_str();
    if store::hold_workspace(tx, ws).await?.is_none() {
        if own::is_closed(tx, Some(ws)).await? {
            queue(tx, customer).await?;
            queue(tx, Some(subscription)).await?;
        }
        return Ok(());
    }
    store::lock(tx, ws).await?;
    store::keep_customer(tx, ws, customer).await?;
    let Some(id) = invoice["id"].as_str() else {
        return Ok(());
    };
    let reason = invoice["billing_reason"].as_str();
    let opens = matches!(reason, Some("subscription_create" | "subscription_cycle"));
    // The line of the latest period, and of its lines the one with most seats. A change within a
    // period also has a line that gives back the old number: that one is not a charge.
    let line = invoice["lines"]["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|line| opens || line["amount"].as_i64().is_some_and(|amount| amount > 0))
        .filter_map(|line| {
            let start = line["period"]["start"].as_i64()?;
            let end = line["period"]["end"].as_i64()?;
            let seats = line["quantity"]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())?;
            Some((start, end, seats))
        })
        .max();
    let payment = invoice["payment_intent"].as_str();
    let start = line.filter(|_| opens).map(|line| line.0);
    // Kept with no account: a chargeback finds the subscription through it.
    own::keep_invoice(tx, id, None, subscription, start, payment).await?;
    let monthly = q.plan_credits.saturating_mul(MICRO_PER_CREDIT);
    match line {
        Some((start, end, seats)) if opens => {
            store::open_period(tx, ws, subscription, (start, end), seats, monthly).await
        }
        Some((_, end, seats)) if reason == Some("subscription_update") => {
            store::pay_for(&mut *tx, ws, subscription, seats, Some(end), monthly).await
        }
        _ => Ok(()),
    }
}
