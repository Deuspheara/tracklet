//! Stripe's signed events: what was paid, and what it gives the account.
//!
//! Owns: `POST /api/billing/stripe/webhook` and what each event means. Not allowed: SQL
//! (`store`), or logging an event's body.
use super::{PROVIDER, cancel_due, config, queue, store, team_events};
use crate::billing::{MICRO_PER_CREDIT, Quotas};
use crate::{error::*, state::AppState};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::Value as J;
use sha2::Sha256;
use sqlx::PgConnection;
use uuid::Uuid;

/// How far from now an event may be signed.
const WINDOW_SECS: i64 = 300;
/// The currency of the prices. Stripe states a payment in it even when it showed the buyer
/// another one.
const CURRENCY: &str = "eur";
/// All of a payment, in millionths.
const WHOLE: i64 = 1_000_000;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/billing/stripe/webhook", post(receive))
}

/// Whether `header` (`t=…,v1=…`) signs `body` with `secret`, close enough to `now`.
fn signed(secret: &str, header: &str, body: &[u8], now: i64) -> bool {
    let mut at = None;
    let mut given = vec![];
    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", t)) => at = Some(t),
            Some(("v1", v1)) => given.push(v1),
            _ => {}
        }
    }
    let Some(at) = at else { return false };
    let fresh = at
        .parse::<i64>()
        .is_ok_and(|t| now.saturating_sub(t).saturating_abs() <= WINDOW_SECS);
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(at.as_bytes());
    mac.update(b".");
    mac.update(body);
    // `verify_slice` compares in constant time.
    fresh
        && given
            .iter()
            .filter_map(|hex| unhex(hex))
            .any(|sent| mac.clone().verify_slice(&sent).is_ok())
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

/// The event of a request Stripe signed, of test mode.
fn event_of(secret: &str, headers: &HeaderMap, body: &[u8]) -> ApiResult<J> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !signed(secret, signature, body, now) {
        return Err(ApiError::bad("the signature does not match"));
    }
    let event: J = serde_json::from_slice(body).map_err(|_| ApiError::bad("not an event"))?;
    if event["livemode"] != J::Bool(false) {
        return Err(ApiError::bad("only test mode events are taken"));
    }
    Ok(event)
}

async fn receive(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let stripe = config(&st)?;
    let event = event_of(&stripe.webhook_secret, &headers, &body)?;
    let (Some(id), Some(kind)) = (event["id"].as_str(), event["type"].as_str()) else {
        return Err(ApiError::bad("not an event"));
    };
    let mut tx = st.pg.begin().await?;
    let new = store::first_time(&mut tx, id).await?;
    if new {
        apply(&mut tx, &st.cfg.quotas, kind, &event).await?;
    }
    tx.commit().await?;
    // News of a deleted account's payment queues a cancellation: do not wait for the next pass.
    if new {
        tokio::spawn(async move {
            if let Err(e) = cancel_due(&st).await {
                tracing::warn!(error = %e, "cancelling subscriptions failed");
            }
        });
    }
    Ok(StatusCode::OK)
}

/// Apply an event, in the transaction that keeps its id (or, for one made from what Stripe lists,
/// `reconcile`'s).
pub(super) async fn apply(
    tx: &mut PgConnection,
    q: &Quotas,
    kind: &str,
    event: &J,
) -> sqlx::Result<()> {
    let at = event["created"].as_i64().unwrap_or(0);
    let object = &event["data"]["object"];
    match kind {
        // A slow payment method (a bank debit) completes unpaid and pays later.
        "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
            paid(tx, q, object).await
        }
        "customer.subscription.created"
        | "customer.subscription.updated"
        | "customer.subscription.deleted" => {
            match team_events::of(tx, &object["metadata"], &object["customer"]).await? {
                Some(ws) => team_events::subscription(tx, q, kind, at, ws, object).await,
                None => subscription(tx, q, kind, at, object).await,
            }
        }
        "invoice.paid" => invoice_paid(tx, q, object).await,
        "invoice_payment.paid" => invoice_payment(tx, object).await,
        "charge.refunded" => refunded(tx, object).await,
        "charge.dispute.funds_withdrawn" => disputed(tx, object, at, true).await,
        "charge.dispute.funds_reinstated" => disputed(tx, object, at, false).await,
        "charge.dispute.closed" => dispute_closed(tx, object).await,
        _ => Ok(()),
    }
}

fn uuid(id: &J) -> Option<Uuid> {
    id.as_str().and_then(|id| Uuid::parse_str(id).ok())
}

/// The account `id`, if there is such a person, kept from being deleted until the news is
/// applied. Locked before any of its billing rows, as its deletion does.
async fn account(tx: &mut PgConnection, id: Option<Uuid>) -> sqlx::Result<Option<Uuid>> {
    let Some(id) = id else {
        return Ok(None);
    };
    store::hold_account(tx, id).await
}

/// Whether the account `id` was deleted here. Another server sharing the Stripe account has
/// accounts unknown here: their subscriptions are not ours to cancel.
async fn closed(tx: &mut PgConnection, id: Option<Uuid>) -> sqlx::Result<bool> {
    store::is_closed(tx, id).await
}

/// A finished checkout: remember the customer, and add the credit of a paid pack.
async fn paid(tx: &mut PgConnection, q: &Quotas, session: &J) -> sqlx::Result<()> {
    // A team's checkout names its workspace.
    if let Some(ws) = uuid(&session["metadata"]["workspace_id"]) {
        return team_events::checked_out(tx, ws, session).await;
    }
    let named = uuid(&session["client_reference_id"]);
    let Some(account) = account(tx, named).await? else {
        if closed(tx, named).await? {
            queue(tx, session["customer"].as_str()).await?;
            queue(tx, session["subscription"].as_str()).await?;
        }
        return Ok(());
    };
    store::keep_customer(tx, account, session["customer"].as_str()).await?;
    if session["mode"] != "payment" || session["payment_status"] != "paid" {
        return Ok(());
    }
    let credits = session["metadata"]["credits"]
        .as_str()
        .and_then(|c| c.parse::<i64>().ok())
        .filter(|c| *c > 0);
    let Some(credits) = credits else {
        return Ok(());
    };
    let cost = (
        session["amount_total"].as_i64(),
        session["currency"].as_str(),
    );
    if !enough(cost, q.pack_price_cents) {
        tracing::warn!(
            session = session["id"].as_str(),
            "a pack was paid at another price or in another currency: no credit was given"
        );
        return Ok(());
    }
    let micro = credits.saturating_mul(MICRO_PER_CREDIT);
    let Some(intent) = session["payment_intent"].as_str() else {
        return store::add_bought_credit(tx, account, micro).await;
    };
    if store::grant_payment(tx, intent, account, micro).await? {
        store::add_bought_credit(tx, account, micro).await?;
        settle(tx, intent).await?;
    }
    Ok(())
}

/// Whether what was paid, or is charged each period, is at least the price.
fn enough((amount, currency): (Option<i64>, Option<&str>), price: i64) -> bool {
    currency == Some(CURRENCY) && amount.is_some_and(|amount| amount >= price)
}

/// Money given back for a charge, all or part of it.
async fn refunded(tx: &mut PgConnection, charge: &J) -> sqlx::Result<()> {
    let (Some(intent), Some(amount), Some(back)) = (
        charge["payment_intent"].as_str(),
        charge["amount"].as_i64().filter(|a| *a > 0),
        charge["amount_refunded"].as_i64(),
    ) else {
        return Ok(());
    };
    let share = i128::from(back.clamp(0, amount)) * i128::from(WHOLE) / i128::from(amount);
    store::keep_refund(tx, intent, share as i64).await?;
    settle(tx, intent).await
}

/// A chargeback took the payment's money, or gave it back.
async fn disputed(tx: &mut PgConnection, dispute: &J, at: i64, taken: bool) -> sqlx::Result<()> {
    let Some(intent) = dispute["payment_intent"].as_str() else {
        return Ok(());
    };
    // The account is locked before its payment's rows, as its deletion does.
    let invoiced = store::invoiced(tx, intent).await?;
    let invoiced = account(tx, invoiced).await?;
    store::keep_dispute(tx, intent, taken, at).await?;
    settle(tx, intent).await?;
    match invoiced {
        Some(account) => {
            store::lock_subscription(tx, account).await?;
            entitle(tx, account).await
        }
        None => Ok(()),
    }
}

/// A chargeback this server lost ends the subscription it was about: it is charged no more.
async fn dispute_closed(tx: &mut PgConnection, dispute: &J) -> sqlx::Result<()> {
    let (Some("lost"), Some(intent)) = (
        dispute["status"].as_str(),
        dispute["payment_intent"].as_str(),
    ) else {
        return Ok(());
    };
    let subscription = store::invoiced_subscription(tx, intent).await?;
    queue(tx, subscription.as_deref()).await
}

/// Give or take the plan by all that is known of the account's subscription.
async fn entitle(tx: &mut PgConnection, account: Uuid) -> sqlx::Result<()> {
    if store::entitled(tx, account).await? {
        store::grant_plan(tx, account, PROVIDER).await
    } else {
        store::take_plan(tx, account, PROVIDER).await
    }
}

/// A subscription's invoice was paid: the period it is for is open.
async fn invoice_paid(tx: &mut PgConnection, q: &Quotas, invoice: &J) -> sqlx::Result<()> {
    // Newer API versions name the subscription under `parent`, older ones on the invoice.
    let newer = &invoice["parent"]["subscription_details"];
    let subscription = newer["subscription"]
        .as_str()
        .or_else(|| invoice["subscription"].as_str());
    let (Some(id), Some(subscription)) = (invoice["id"].as_str(), subscription) else {
        return Ok(());
    };
    let older = &invoice["subscription_details"];
    let metadata = match newer["metadata"].is_null() {
        true => &older["metadata"],
        false => &newer["metadata"],
    };
    if let Some(ws) = team_events::of(tx, metadata, &invoice["customer"]).await? {
        return team_events::invoice_paid(tx, q, ws, subscription, invoice).await;
    }
    let named =
        uuid(&newer["metadata"]["account_id"]).or_else(|| uuid(&older["metadata"]["account_id"]));
    let customer = invoice["customer"].as_str();
    let known = match account(tx, named).await? {
        Some(known) => Some(known),
        None => {
            let owner = store::owner_of(tx, customer).await?;
            account(tx, owner).await?
        }
    };
    let Some(account) = known else {
        if closed(tx, named).await? {
            queue(tx, customer).await?;
            queue(tx, Some(subscription)).await?;
        }
        return Ok(());
    };
    store::lock_subscription(tx, account).await?;
    store::keep_customer(tx, account, customer).await?;
    // Only an invoice for a first or a next period opens one, not one for a change within it.
    let opens = matches!(
        invoice["billing_reason"].as_str(),
        Some("subscription_create" | "subscription_cycle")
    );
    let lines = invoice["lines"]["data"].as_array();
    let start = lines
        .into_iter()
        .flatten()
        .filter_map(|line| line["period"]["start"].as_i64())
        .max()
        .filter(|_| opens);
    let payment = invoice["payment_intent"].as_str();
    store::keep_invoice(tx, id, Some(account), subscription, start, payment).await?;
    entitle(tx, account).await
}

/// Which payment paid which invoice, so that a chargeback finds its subscription.
async fn invoice_payment(tx: &mut PgConnection, paid: &J) -> sqlx::Result<()> {
    let (Some(invoice), Some(intent)) = (
        paid["invoice"].as_str(),
        paid["payment"]["payment_intent"].as_str(),
    ) else {
        return Ok(());
    };
    let invoiced = store::keep_invoice_payment(tx, invoice, intent).await?;
    match account(tx, invoiced).await? {
        Some(account) => {
            store::lock_subscription(tx, account).await?;
            entitle(tx, account).await
        }
        None => Ok(()),
    }
}

/// Make the account's bought credit match what was refunded or disputed of one payment. Credit
/// already spent is not owed: the balance is not taken below zero, so a refund never eats into
/// another allowance.
async fn settle(tx: &mut PgConnection, intent: &str) -> sqlx::Result<()> {
    let Some(p) = store::lock_payment(tx, intent).await? else {
        return Ok(());
    };
    let Some(account) = p.account_id else {
        return Ok(());
    };
    let share = if p.disputed { WHOLE } else { p.refunded_ppm };
    let due = (i128::from(p.granted_micro) * i128::from(share) / i128::from(WHOLE)) as i64;
    // Down to nothing at most when taking.
    let change = match due - p.due_micro {
        more if more > 0 => more.min(store::bought_left(tx, account).await?.max(0)),
        // What was taken beyond what is still due.
        _ => -(p.taken_micro - due).max(0),
    };
    store::add_bought_credit(tx, account, -change).await?;
    store::keep_settled(tx, intent, due, p.taken_micro + change).await
}

/// The account a subscription is of: the one it names, else its customer's.
async fn subscriber(tx: &mut PgConnection, sub: &J) -> sqlx::Result<Option<Uuid>> {
    if let Some(known) = account(tx, uuid(&sub["metadata"]["account_id"])).await? {
        return Ok(Some(known));
    }
    let owner = store::owner_of(tx, sub["customer"].as_str()).await?;
    account(tx, owner).await
}

/// A subscription of no account here: cancelled when it is a deleted account's and still runs.
async fn orphaned(tx: &mut PgConnection, kind: &str, sub: &J) -> sqlx::Result<()> {
    let over = kind == "customer.subscription.deleted"
        || matches!(
            sub["status"].as_str(),
            Some("canceled" | "incomplete_expired")
        );
    if !over && closed(tx, uuid(&sub["metadata"]["account_id"])).await? {
        queue(tx, sub["customer"].as_str()).await?;
        queue(tx, sub["id"].as_str()).await?;
    }
    Ok(())
}

/// News of a subscription: whether the account has the plan.
async fn subscription(
    tx: &mut PgConnection,
    q: &Quotas,
    kind: &str,
    at: i64,
    sub: &J,
) -> sqlx::Result<()> {
    let known = subscriber(tx, sub).await?;
    let (Some(account), Some(id)) = (known, sub["id"].as_str()) else {
        return orphaned(tx, kind, sub).await;
    };
    let (current, newest) = store::lock_subscription(tx, account).await?;
    let item = &sub["items"]["data"][0];
    let price = &item["price"];
    let cost = (price["unit_amount"].as_i64(), price["currency"].as_str());
    let running = kind != "customer.subscription.deleted"
        && matches!(sub["status"].as_str(), Some("active" | "trialing"));
    let active = running && enough(cost, q.plan_price_cents);
    if running && !active {
        tracing::warn!(
            subscription = id,
            "a subscription runs at another price or currency: it gives no plan"
        );
    }
    // Older than what is kept; "created" says the least of two events of one second.
    let stale = at < newest || (at == newest && kind == "customer.subscription.created");
    // The end of a subscription that is not the one in force takes nothing away.
    let other = !active && current.is_some_and(|current| current != id);
    if stale || other {
        return Ok(());
    }
    let customer = sub["customer"].as_str();
    let outside_eu = sub["metadata"]["outside_eu"] == "true";
    store::keep_subscription(tx, account, id, at, customer, active, outside_eu).await?;
    entitle(tx, account).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_counts_for_its_body_and_for_a_while() {
        let sign = |t: i64, body: &str| {
            let mut mac = Hmac::<Sha256>::new_from_slice(b"whsec").unwrap();
            mac.update(format!("{t}.{body}").as_bytes());
            let hex: String = mac
                .finalize()
                .into_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            format!("t={t},v1={hex}")
        };
        let header = sign(1_000, "{}");
        assert!(signed("whsec", &header, b"{}", 1_200));
        assert!(!signed("whsec", &header, b"{ }", 1_000));
        assert!(!signed("other", &header, b"{}", 1_000));
        assert!(!signed("whsec", &header, b"{}", 1_301));
        assert!(!signed("whsec", &header, b"{}", 699));
        assert!(!signed("whsec", "t=1000", b"{}", 1_000));
        assert!(!signed("whsec", "", b"{}", 1_000));
    }
}
