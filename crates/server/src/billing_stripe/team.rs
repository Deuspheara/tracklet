//! One subscription for a workspace, with a number of seats at the monthly price each. An admin
//! buys it, changes the number and gives the seats; the caller checks who asks.
//!
//! More seats are charged at once, for what is left of the period, and count only once paid.
//! Fewer seats lower the next invoice and give nothing back, so seats already paid for in the
//! period can be taken again without paying twice. From just before a period ends until its next
//! invoice is paid, the number does not change: what was paid for is not settled.
//!
//! Owns: `checkout`, `portal`, `overview`, `set_quantity`, `give`, `take`, `close`. Depends on:
//! `team_store`, `one_plan::running`. Not allowed: SQL; checking the caller's role.
use super::one_plan::{ask, running};
use super::team_store::{self as store, Given, Team};
use super::{
    ADDED, FROM_PORTAL, StripeConfig, billing_screen, call, config, page, queue, reference,
    unreachable,
};
use crate::billing::{BillingConfig, MICRO_PER_CREDIT};
use crate::{error::*, state::AppState};
use axum::http::{Method, StatusCode};
use serde_json::Value as J;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// The most seats one subscription takes here.
const MOST_SEATS: i32 = 1_000;

/// How long before the paid period ends the seats stop changing: Stripe's clock, not ours, says
/// when the next period's invoice is drawn up.
const RENEWAL_MARGIN: i64 = 300;

fn unix_now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn refused(why: &str) -> ApiError {
    ApiError(StatusCode::CONFLICT, why.into())
}

/// The seat's price, on a server that sells seats.
fn seat_price(st: &AppState) -> ApiResult<(&StripeConfig, &str)> {
    let stripe = config(st)?;
    match &stripe.price_seat {
        Some(price) => Ok((stripe, price)),
        None => Err(ApiError::not_found(
            "team plans are not sold on this server",
        )),
    }
}

fn counted(seats: i32) -> ApiResult<i32> {
    match seats {
        1..=MOST_SEATS => Ok(seats),
        _ => Err(ApiError::bad("seats is a number from 1 to 1000")),
    }
}

async fn claim(st: &AppState, ws: Uuid) -> ApiResult<()> {
    // Two requests at once would each find nothing running, or charge for seats twice.
    match store::claim(&st.pg, ws).await? {
        true => Ok(()),
        false => Err(refused("another change is being made: try again shortly")),
    }
}

/// The address of a page to subscribe `seats` seats on, for a workspace with nothing running.
pub async fn checkout(st: &AppState, ws: Uuid, admin: Uuid, seats: i32) -> ApiResult<String> {
    let (stripe, price) = seat_price(st)?;
    let seats = counted(seats)?.to_string();
    claim(st, ws).await?;
    let made = open(st, stripe, price, (ws, admin), &seats).await;
    let session = made.as_ref().ok().and_then(|(_, id)| id.as_deref());
    store::release(&st.pg, ws, session).await?;
    Ok(made?.0)
}

async fn open(
    st: &AppState,
    stripe: &StripeConfig,
    price: &str,
    (ws, admin): (Uuid, Uuid),
    seats: &str,
) -> ApiResult<(String, Option<String>)> {
    let (customer, subscription, session) = store::team(&st.pg, ws)
        .await?
        .map_or((None, None, None), |t| {
            (t.customer_id, t.subscription_id, t.plan_session)
        });
    let kept = (customer.clone(), subscription, session);
    match running(st, stripe, kept).await? {
        None => {}
        // A payment failed: the portal is where it is put right.
        Some(state) if matches!(state.as_str(), "past_due" | "unpaid") => {
            return Ok((portal(st, ws, admin).await?, None));
        }
        Some(_) => return Err(refused("this workspace has a team plan already")),
    }
    let done = billing_screen(st, admin, Some(ws), ADDED).await?;
    let cancelled = billing_screen(st, admin, Some(ws), None).await?;
    let id = ws.to_string();
    let mut form = vec![
        ("mode", "subscription"),
        ("client_reference_id", id.as_str()),
        ("success_url", done.as_str()),
        ("cancel_url", cancelled.as_str()),
        ("line_items[0][price]", price),
        ("line_items[0][quantity]", seats),
        ("metadata[workspace_id]", id.as_str()),
        ("subscription_data[metadata][workspace_id]", id.as_str()),
        // The company's name, if the buyer has one.
        ("name_collection[business][enabled]", "true"),
        ("name_collection[business][optional]", "true"),
    ];
    match stripe.managed {
        // Stripe is the seller: it collects tax details itself and refuses these settings.
        true => form.push(("managed_payments[enabled]", "true")),
        false => {
            form.push(("payment_method_types[0]", "card"));
            form.push(("tax_id_collection[enabled]", "true"));
        }
    }
    if let Some(customer) = &customer {
        form.push(("customer", customer.as_str()));
        if !stripe.managed {
            // Required to collect a tax id for a customer that exists.
            form.push(("customer_update[name]", "auto"));
            form.push(("customer_update[address]", "auto"));
        }
    }
    page(st, "/v1/checkout/sessions", &form).await
}

/// The address of Stripe's page for the workspace's payment method, invoices and cancellation.
pub async fn portal(st: &AppState, ws: Uuid, admin: Uuid) -> ApiResult<String> {
    config(st)?;
    let customer = store::team(&st.pg, ws)
        .await?
        .and_then(|t| t.customer_id)
        .ok_or_else(|| ApiError::not_found("this workspace has bought nothing here"))?;
    let back = billing_screen(st, admin, Some(ws), FROM_PORTAL).await?;
    let form = [
        ("customer", customer.as_str()),
        ("return_url", back.as_str()),
    ];
    Ok(page(st, "/v1/billing_portal/sessions", &form).await?.0)
}

/// What an admin is shown.
pub struct Overview {
    pub sells: bool,
    pub running: bool,
    /// A payment failed and is still due.
    pub payment_failed: bool,
    pub seats: i32,
    /// The seats a charge has paid for in the period.
    pub paid_seats: i32,
    /// When the paid period ends (Unix seconds); none until the first invoice is paid.
    pub paid_until: Option<i64>,
    pub holders: Vec<Uuid>,
}

pub async fn overview(st: &AppState, ws: Uuid) -> ApiResult<Overview> {
    let team = store::team(&st.pg, ws).await?;
    let running = team.as_ref().is_some_and(|t| t.running);
    Ok(Overview {
        sells: seat_price(st).is_ok(),
        running,
        payment_failed: team.as_ref().is_some_and(|t| t.payment_failed),
        seats: team.as_ref().filter(|_| running).map_or(0, |t| t.quantity),
        paid_seats: team
            .as_ref()
            .filter(|_| running)
            .map_or(0, |t| t.paid_seats),
        paid_until: team.and_then(|t| t.paid_until).filter(|_| running),
        holders: store::holders(&st.pg, ws).await?,
    })
}

/// Change the number of seats. `Some`: the page where the charge for more seats must still be
/// confirmed; until it is, the number stays as it was.
pub async fn set_quantity(st: &AppState, ws: Uuid, seats: i32) -> ApiResult<Option<String>> {
    let (stripe, _) = seat_price(st)?;
    let seats = counted(seats)?;
    claim(st, ws).await?;
    let changed = change(st, stripe, ws, seats).await;
    store::release(&st.pg, ws, None).await?;
    changed
}

async fn change(
    st: &AppState,
    stripe: &StripeConfig,
    ws: Uuid,
    seats: i32,
) -> ApiResult<Option<String>> {
    let team = store::team(&st.pg, ws).await?.filter(|t| t.running);
    let Some(team) = team else {
        return Err(refused("this workspace has no team plan"));
    };
    if seats == team.quantity {
        return Ok(None);
    }
    if (seats as usize) < store::holders(&st.pg, ws).await?.len() {
        return Err(refused("take seats back before lowering their number"));
    }
    let renews_at = team.paid_until.map(|end| end - RENEWAL_MARGIN);
    if renews_at.is_none_or(|at| at <= unix_now()) {
        return Err(refused(
            "the plan is renewing: try again once its payment is in",
        ));
    }
    // Up to what the period was paid for, nothing is charged.
    let paid = team.paid_seats;
    if seats <= paid {
        return update(st, stripe, ws, &team, seats, false).await;
    }
    // More is charged from the number Stripe has, so that must be the paid one. Bringing it there
    // here would stay if the charge then failed, and the next invoice would bill it.
    if team.quantity < paid {
        return Err(refused(&format!(
            "set the number back to {paid} first, which is free, then add seats"
        )));
    }
    if team.quantity > paid {
        return Err(refused(
            "the payment for seats added earlier is not in yet: try again shortly",
        ));
    }
    update(st, stripe, ws, &team, seats, true).await
}

async fn update(
    st: &AppState,
    stripe: &StripeConfig,
    ws: Uuid,
    team: &Team,
    seats: i32,
    charge: bool,
) -> ApiResult<Option<String>> {
    let (Some(subscription), Some(item)) = (&team.subscription_id, &team.item_id) else {
        return Err(refused("this workspace has no team plan"));
    };
    if !reference(subscription, "sub_") || !reference(item, "si_") {
        return Err(refused("this workspace has no team plan"));
    }
    let path = format!("/v1/subscriptions/{subscription}");
    let count = seats.to_string();
    let mut form = vec![
        ("items[0][id]", item.as_str()),
        ("items[0][quantity]", count.as_str()),
    ];
    if charge {
        form.extend([
            ("proration_behavior", "always_invoice"),
            // The change is made only if its invoice is paid.
            ("payment_behavior", "pending_if_incomplete"),
            ("expand[0]", "latest_invoice"),
        ]);
    } else {
        form.push(("proration_behavior", "none"));
    }
    let (status, answer) = call(st, stripe, Method::POST, &path, Some(&form))
        .await
        .map_err(|why| unreachable(&path, why))?;
    if status == StatusCode::PAYMENT_REQUIRED {
        return Err(refused("the payment for more seats was declined"));
    }
    if !status.is_success() {
        return Err(unreachable(&path, format!("status {}", status.as_u16())));
    }
    // What Stripe says the subscription has now: the old number while the charge is pending.
    let now = answer["items"]["data"][0]["quantity"]
        .as_i64()
        .and_then(|q| i32::try_from(q).ok());
    if let Some(now) = now {
        store::keep_quantity(&st.pg, ws, now).await?;
    }
    if answer["pending_update"].is_null() {
        if let Some(now) = now.filter(|_| charge) {
            let monthly = st.cfg.quotas.plan_credits.saturating_mul(MICRO_PER_CREDIT);
            store::pay_for(&st.pg, ws, subscription, now, None, monthly).await?;
        }
        return Ok(None);
    }
    let invoice = &answer["latest_invoice"];
    // Voiding the invoice drops the change that waits for it, so that nothing is left to pay.
    if declined(st, stripe, invoice).await && void(st, stripe, invoice).await {
        return Err(refused("the payment for more seats was declined"));
    }
    match invoice["hosted_invoice_url"].as_str() {
        Some(url) => Ok(Some(url.to_string())),
        None => Err(refused("the payment for more seats did not go through")),
    }
}

/// Whether the card was refused. A bank that asks the payer to confirm has not refused it: the
/// invoice's page is where they do. Not knowing counts as not refused.
async fn declined(st: &AppState, stripe: &StripeConfig, invoice: &J) -> bool {
    matches!(
        intent(st, stripe, invoice).await,
        Ok(Some(intent)) if intent["status"] == "requires_payment_method"
    )
}

/// The payment that was tried for an invoice. Newer API versions do not name it on the invoice.
async fn intent(st: &AppState, stripe: &StripeConfig, invoice: &J) -> ApiResult<Option<J>> {
    let mut id = invoice["payment_intent"].as_str().map(String::from);
    if id.is_none()
        && let Some(invoice) = invoice["id"].as_str().filter(|id| reference(id, "in_"))
    {
        let path = format!("/v1/invoice_payments?invoice={invoice}");
        let listed = ask(st, stripe, Method::GET, &path).await?;
        id = listed.and_then(|l| {
            let intent = l["data"][0]["payment"]["payment_intent"].as_str();
            intent.map(String::from)
        });
    }
    let Some(id) = id.filter(|id| reference(id, "pi_")) else {
        return Ok(None);
    };
    let path = format!("/v1/payment_intents/{id}");
    ask(st, stripe, Method::GET, &path).await
}

async fn void(st: &AppState, stripe: &StripeConfig, invoice: &J) -> bool {
    let Some(id) = invoice["id"].as_str().filter(|id| reference(id, "in_")) else {
        return false;
    };
    let path = format!("/v1/invoices/{id}/void");
    match call(st, stripe, Method::POST, &path, Some(&[])).await {
        Ok((status, _)) if status.is_success() => true,
        _ => {
            tracing::warn!(invoice = id, "a declined charge could not be voided");
            false
        }
    }
}

/// Give a member a seat.
pub async fn give(st: &AppState, ws: Uuid, account: Uuid) -> ApiResult<()> {
    config(st)?;
    match store::give(&st.pg, ws, account).await? {
        Given::Yes => Ok(()),
        Given::NotAMember => Err(ApiError::not_found("no such member")),
        Given::NoPlan => Err(refused("this workspace has no team plan")),
        Given::NoFreeSeat => Err(refused("every seat is taken")),
    }
}

/// Take a member's seat back.
pub async fn take(st: &AppState, ws: Uuid, account: Uuid) -> ApiResult<()> {
    config(st)?;
    Ok(store::take(&st.pg, ws, account).await?)
}

/// The workspace is being deleted: note what the provider must stop charging.
pub async fn close(st: &AppState, ws: Uuid) -> sqlx::Result<()> {
    let selling = matches!(st.cfg.billing, BillingConfig::Stripe(_));
    let mut tx = st.pg.begin().await?;
    let known = store::closing(&mut tx, ws).await?;
    if known.is_none() && !selling {
        return Ok(());
    }
    super::store::note_closed(&mut tx, ws).await?;
    if let Some((customer, subscription)) = known {
        queue(&mut tx, customer.as_deref()).await?;
        queue(&mut tx, subscription.as_deref()).await?;
    }
    tx.commit().await
}
