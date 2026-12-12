//! Stripe's signed events: what was paid, and what it gives the account.
//!
//! Owns: `POST /api/billing/stripe/webhook` and what each event means. Not allowed: SQL
//! (`store`), or logging an event's body.
use super::{PROVIDER, cancel_due, config, queue, store};
use crate::billing::MICRO_PER_CREDIT;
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
        apply(&mut tx, kind, &event).await?;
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

/// Apply a new event, in the transaction that keeps its id.
async fn apply(tx: &mut PgConnection, kind: &str, event: &J) -> sqlx::Result<()> {
    let object = &event["data"]["object"];
    match kind {
        // A slow payment method (a bank debit) completes unpaid and pays later.
        "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
            paid(tx, object).await
        }
        "customer.subscription.created"
        | "customer.subscription.updated"
        | "customer.subscription.deleted" => {
            let at = event["created"].as_i64().unwrap_or(0);
            subscription(tx, kind, at, object).await
        }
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
async fn paid(tx: &mut PgConnection, session: &J) -> sqlx::Result<()> {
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
    store::add_bought_credit(tx, account, credits.saturating_mul(MICRO_PER_CREDIT)).await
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
async fn subscription(tx: &mut PgConnection, kind: &str, at: i64, sub: &J) -> sqlx::Result<()> {
    let known = subscriber(tx, sub).await?;
    let (Some(account), Some(id)) = (known, sub["id"].as_str()) else {
        return orphaned(tx, kind, sub).await;
    };
    let (current, newest) = store::lock_subscription(tx, account).await?;
    let active = kind != "customer.subscription.deleted"
        && matches!(sub["status"].as_str(), Some("active" | "trialing"));
    // Older than what is kept; "created" says the least of two events of one second.
    let stale = at < newest || (at == newest && kind == "customer.subscription.created");
    // The end of a subscription that is not the one in force takes nothing away.
    let other = !active && current.is_some_and(|current| current != id);
    if stale || other {
        return Ok(());
    }
    store::keep_subscription(tx, account, id, at, sub["customer"].as_str()).await?;
    if active {
        store::grant_plan(tx, account, PROVIDER).await
    } else {
        store::take_plan(tx, account, PROVIDER).await
    }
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
