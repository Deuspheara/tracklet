//! Stripe, in test mode only: the pages where a person pays (hosted by Stripe, so no card data
//! reaches this server) and the signed events that say what was paid.
//!
//! An event is applied once, in one transaction with its id, and events of live mode are refused.
//! Events arrive in any order: subscription news older than what is kept is ignored.
//!
//! A deleted account is charged no more: its subscriptions are queued in the transaction that
//! deletes it and cancelled until the provider confirms, so a provider that is down neither
//! blocks the deletion nor gets the cancellation lost.
//!
//! Owns: `StripeConfig`, `Purchase`, `checkout`, `portal`, `close_account`, `cancel_due`,
//! `POST /api/billing/stripe/webhook`, tables `billing_customers`, `billing_events`,
//! `billing_closed`, `billing_cancellations`. Writes: `billing_entitlements`, bought credit in
//! `ai_wallets`. Depends on: `billing`.
//! Not allowed: a live key; sending Stripe a person's address or name; logging an event's body.
use crate::billing::{BillingConfig, MICRO_PER_CREDIT};
use crate::{error::*, state::AppState};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, header},
    routing::post,
};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::Value as J;
use sha2::Sha256;
use sqlx::PgConnection;
use std::time::Duration;
use uuid::Uuid;

pub const PROVIDER: &str = "stripe";
const API: &str = "https://api.stripe.com";
/// How far from now an event may be signed.
const WINDOW_SECS: i64 = 300;
const TIMEOUT: Duration = Duration::from_secs(15);
/// How many queued cancellations one pass takes.
const PASS: i64 = 20;

#[derive(Clone, PartialEq, Eq)]
pub struct StripeConfig {
    pub secret_key: String,
    pub webhook_secret: String,
    /// The price ids of the monthly plan and of one credit pack.
    pub price_plan: String,
    pub price_pack: String,
    /// `https://api.stripe.com`; tests point it at a stand-in.
    pub api_url: String,
}

/// The keys are never printed.
impl std::fmt::Debug for StripeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StripeConfig").finish_non_exhaustive()
    }
}

impl StripeConfig {
    pub fn from_vars(var: &impl Fn(&str) -> Option<String>) -> Result<Self, &'static str> {
        let need = |name: &str, why: &'static str| {
            var(name)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .ok_or(why)
        };
        let secret_key = need(
            "STRIPE_SECRET_KEY",
            "BILLING=stripe needs STRIPE_SECRET_KEY",
        )?;
        if !secret_key.starts_with("sk_test_") && !secret_key.starts_with("rk_test_") {
            return Err("STRIPE_SECRET_KEY is not a test key: only test mode is supported");
        }
        Ok(StripeConfig {
            secret_key,
            webhook_secret: need(
                "STRIPE_WEBHOOK_SECRET",
                "BILLING=stripe needs STRIPE_WEBHOOK_SECRET",
            )?,
            price_plan: need(
                "STRIPE_PRICE_PLAN",
                "BILLING=stripe needs STRIPE_PRICE_PLAN",
            )?,
            price_pack: need(
                "STRIPE_PRICE_CREDITS",
                "BILLING=stripe needs STRIPE_PRICE_CREDITS",
            )?,
            api_url: API.into(),
        })
    }
}

/// What can be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purchase {
    Plan,
    Credits,
}

fn config(st: &AppState) -> ApiResult<&StripeConfig> {
    match &st.cfg.billing {
        BillingConfig::Stripe(stripe) => Ok(stripe),
        _ => Err(ApiError::not_found("nothing is sold on this server")),
    }
}

/// Ask Stripe, with a form when something is posted: the status and what it answered.
async fn call(
    st: &AppState,
    stripe: &StripeConfig,
    method: Method,
    path: &str,
    form: Option<&[(&str, &str)]>,
) -> Result<(StatusCode, J), String> {
    let mut request = st
        .http
        .request(method, format!("{}{path}", stripe.api_url))
        .bearer_auth(&stripe.secret_key)
        .timeout(TIMEOUT);
    if let Some(form) = form {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form)
            .finish();
        request = request
            .header(
                header::CONTENT_TYPE.as_str(),
                "application/x-www-form-urlencoded",
            )
            .body(body);
    }
    let answer = request
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    let status = answer.status();
    let answer = answer
        .json()
        .await
        .map_err(|e| e.without_url().to_string())?;
    Ok((status, answer))
}

/// Post a form to Stripe and give the `url` of what it made.
async fn page(st: &AppState, path: &str, form: &[(&str, &str)]) -> ApiResult<String> {
    let stripe = config(st)?;
    let failed = |why: String| {
        tracing::warn!(why, path, "the payment provider did not answer as asked");
        ApiError(
            StatusCode::BAD_GATEWAY,
            "the payment provider could not be reached".into(),
        )
    };
    let (status, answer) = call(st, stripe, Method::POST, path, Some(form))
        .await
        .map_err(failed)?;
    match answer["url"].as_str() {
        Some(url) if status.is_success() => Ok(url.to_string()),
        _ => Err(failed(format!("status {}", status.as_u16()))),
    }
}

async fn customer(st: &AppState, account: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT customer_id FROM billing_customers WHERE account_id = $1")
        .bind(account)
        .fetch_optional(&st.pg)
        .await
        .map(Option::flatten)
}

/// The address of Stripe's page where `account` pays for `what`.
pub async fn checkout(st: &AppState, account: Uuid, what: Purchase) -> ApiResult<String> {
    let stripe = config(st)?;
    if what == Purchase::Plan && crate::billing::wallet(st, account).await?.plan {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "you have the plan already".into(),
        ));
    }
    let back = format!("{}/", st.cfg.public_url.trim_end_matches('/'));
    let id = account.to_string();
    let credits = st.cfg.quotas.pack_credits.to_string();
    let customer = customer(st, account).await?;
    let mut form = vec![
        ("client_reference_id", id.as_str()),
        ("success_url", back.as_str()),
        ("cancel_url", back.as_str()),
        ("line_items[0][quantity]", "1"),
        ("payment_method_types[0]", "card"),
    ];
    match what {
        Purchase::Plan => form.extend([
            ("mode", "subscription"),
            ("line_items[0][price]", stripe.price_plan.as_str()),
            ("subscription_data[metadata][account_id]", id.as_str()),
        ]),
        Purchase::Credits => form.extend([
            ("mode", "payment"),
            ("line_items[0][price]", stripe.price_pack.as_str()),
            ("metadata[credits]", credits.as_str()),
        ]),
    }
    match &customer {
        Some(customer) => form.push(("customer", customer.as_str())),
        // A one-time payment makes no customer unless asked, and the portal needs one.
        None if what == Purchase::Credits => form.push(("customer_creation", "always")),
        None => {}
    }
    page(st, "/v1/checkout/sessions", &form).await
}

/// The address of Stripe's page where `account` changes or cancels what it pays for.
pub async fn portal(st: &AppState, account: Uuid) -> ApiResult<String> {
    config(st)?;
    let customer = customer(st, account)
        .await?
        .ok_or_else(|| ApiError::not_found("you have bought nothing here"))?;
    let back = format!("{}/", st.cfg.public_url.trim_end_matches('/'));
    let form = [
        ("customer", customer.as_str()),
        ("return_url", back.as_str()),
    ];
    page(st, "/v1/billing_portal/sessions", &form).await
}

/// Whether `id` is a reference of the kind `prefix` names, safe to put in a path.
fn reference(id: &str, prefix: &str) -> bool {
    id.starts_with(prefix) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

async fn queue(tx: &mut PgConnection, target: Option<&str>) -> sqlx::Result<()> {
    let Some(target) = target.filter(|t| reference(t, "sub_") || reference(t, "cus_")) else {
        return Ok(());
    };
    sqlx::query("INSERT INTO billing_cancellations (target) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(target)
        .execute(tx)
        .await?;
    Ok(())
}

/// The first step of the transaction that deletes `account`: note what the provider must stop
/// charging. A server that does not sell and never did writes nothing here.
pub async fn close_account(
    st: &AppState,
    tx: &mut PgConnection,
    account: Uuid,
) -> sqlx::Result<()> {
    // News of a payment that is being applied is waited for, and later news waits for this.
    sqlx::query("SELECT id FROM accounts WHERE id = $1 FOR UPDATE")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    let known: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT customer_id, subscription_id FROM billing_customers WHERE account_id = $1",
    )
    .bind(account)
    .fetch_optional(&mut *tx)
    .await?;
    let selling = matches!(st.cfg.billing, BillingConfig::Stripe(_));
    if known.is_none() && !selling {
        return Ok(());
    }
    sqlx::query("INSERT INTO billing_closed (account_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    let Some((customer, subscription)) = known else {
        return Ok(());
    };
    if !selling {
        tracing::warn!(
            "a deleted account has paid here: its subscription is cancelled once BILLING=stripe \
             is set again; cancel it at Stripe until then"
        );
    }
    queue(tx, customer.as_deref()).await?;
    queue(tx, subscription.as_deref()).await
}

/// Cancel what is queued. What the provider did not confirm stays for the next pass.
pub async fn cancel_due(st: &AppState) -> sqlx::Result<()> {
    let BillingConfig::Stripe(stripe) = &st.cfg.billing else {
        return Ok(());
    };
    let due: Vec<String> = sqlx::query_scalar(
        "SELECT target FROM billing_cancellations
         ORDER BY tried_at NULLS FIRST, created_at LIMIT $1",
    )
    .bind(PASS)
    .fetch_all(&st.pg)
    .await?;
    for target in due {
        let done = if reference(&target, "cus_") {
            cancel_all(st, stripe, &target).await
        } else {
            cancel(st, stripe, &target).await
        };
        let sql = match done {
            Ok(()) => "DELETE FROM billing_cancellations WHERE target = $1",
            Err(why) => {
                tracing::warn!(why, target, "a subscription is not cancelled yet");
                "UPDATE billing_cancellations SET tried_at = now() WHERE target = $1"
            }
        };
        sqlx::query(sql).bind(&target).execute(&st.pg).await?;
    }
    Ok(())
}

/// Stripe knows nothing by this reference: there is nothing left to cancel with this key.
fn missing(target: &str, answer: &J) -> bool {
    let missing = answer["error"]["code"] == "resource_missing";
    if missing {
        tracing::warn!(target, "the payment provider does not know what to cancel");
    }
    missing
}

/// Cancel one subscription now, without a refund for the rest of its period.
async fn cancel(st: &AppState, stripe: &StripeConfig, id: &str) -> Result<(), String> {
    let path = format!("/v1/subscriptions/{id}");
    let (status, answer) = call(st, stripe, Method::DELETE, &path, None).await?;
    if status.is_success() || missing(id, &answer) {
        return Ok(());
    }
    // Refused: it may have ended already.
    let (_, now) = call(st, stripe, Method::GET, &path, None).await?;
    match now["status"].as_str() {
        Some("canceled" | "incomplete_expired") => Ok(()),
        _ => Err(format!("status {}", status.as_u16())),
    }
}

/// Cancel every subscription of a customer: two checkouts may both have been paid.
async fn cancel_all(st: &AppState, stripe: &StripeConfig, customer: &str) -> Result<(), String> {
    let path = format!("/v1/subscriptions?customer={customer}&limit=100");
    let (status, answer) = call(st, stripe, Method::GET, &path, None).await?;
    if missing(customer, &answer) {
        return Ok(());
    }
    let Some(found) = answer["data"].as_array().filter(|_| status.is_success()) else {
        return Err(format!("status {}", status.as_u16()));
    };
    for id in found.iter().filter_map(|s| s["id"].as_str()) {
        if reference(id, "sub_") {
            cancel(st, stripe, id).await?;
        }
    }
    match answer["has_more"].as_bool() {
        Some(true) => Err("more subscriptions are left".into()),
        _ => Ok(()),
    }
}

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

async fn receive(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<StatusCode> {
    let stripe = config(&st)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !signed(&stripe.webhook_secret, signature, &body, now) {
        return Err(ApiError::bad("the signature does not match"));
    }
    let event: J = serde_json::from_slice(&body).map_err(|_| ApiError::bad("not an event"))?;
    if event["livemode"] != J::Bool(false) {
        return Err(ApiError::bad("only test mode events are taken"));
    }
    let (Some(id), Some(kind)) = (event["id"].as_str(), event["type"].as_str()) else {
        return Err(ApiError::bad("not an event"));
    };
    let mut tx = st.pg.begin().await?;
    let new = sqlx::query("INSERT INTO billing_events (id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        == 1;
    if new {
        let object = &event["data"]["object"];
        match kind {
            "checkout.session.completed" => paid(&mut tx, object).await?,
            "customer.subscription.created"
            | "customer.subscription.updated"
            | "customer.subscription.deleted" => {
                let at = event["created"].as_i64().unwrap_or(0);
                subscription(&mut tx, kind, at, object).await?
            }
            _ => {}
        }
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

fn uuid(id: &J) -> Option<Uuid> {
    id.as_str().and_then(|id| Uuid::parse_str(id).ok())
}

/// The account `id`, if there is such a person, kept from being deleted until the news is
/// applied. Locked before any of its billing rows, as its deletion does.
async fn account(tx: &mut PgConnection, id: Option<Uuid>) -> sqlx::Result<Option<Uuid>> {
    let Some(id) = id else {
        return Ok(None);
    };
    sqlx::query_scalar("SELECT id FROM accounts WHERE id = $1 FOR KEY SHARE")
        .bind(id)
        .fetch_optional(tx)
        .await
}

/// Whether the account `id` was deleted here. Another server sharing the Stripe account has
/// accounts unknown here: their subscriptions are not ours to cancel.
async fn closed(tx: &mut PgConnection, id: Option<Uuid>) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM billing_closed WHERE account_id = $1)")
        .bind(id)
        .fetch_one(tx)
        .await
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
    sqlx::query(
        "INSERT INTO billing_customers (account_id, customer_id) VALUES ($1, $2)
         ON CONFLICT (account_id) DO UPDATE
             SET customer_id = coalesce($2, billing_customers.customer_id)",
    )
    .bind(account)
    .bind(session["customer"].as_str())
    .execute(&mut *tx)
    .await?;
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
    sqlx::query(
        "INSERT INTO ai_wallets (account_id, period, bought_micro)
         VALUES ($1, date_trunc('month', now() AT TIME ZONE 'utc')::date, $2)
         ON CONFLICT (account_id) DO UPDATE
             SET bought_micro = ai_wallets.bought_micro + $2",
    )
    .bind(account)
    .bind(credits.saturating_mul(MICRO_PER_CREDIT))
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// News of a subscription: whether the account has the plan.
async fn subscription(tx: &mut PgConnection, kind: &str, at: i64, sub: &J) -> sqlx::Result<()> {
    let customer = sub["customer"].as_str();
    let named = uuid(&sub["metadata"]["account_id"]);
    let mut known = account(tx, named).await?;
    if known.is_none() {
        let owner =
            sqlx::query_scalar("SELECT account_id FROM billing_customers WHERE customer_id = $1")
                .bind(customer)
                .fetch_optional(&mut *tx)
                .await?;
        known = account(tx, owner).await?;
    }
    let (Some(account), Some(id)) = (known, sub["id"].as_str()) else {
        let over = kind == "customer.subscription.deleted"
            || matches!(
                sub["status"].as_str(),
                Some("canceled" | "incomplete_expired")
            );
        if !over && closed(tx, named).await? {
            queue(tx, customer).await?;
            queue(tx, sub["id"].as_str()).await?;
        }
        return Ok(());
    };
    sqlx::query("INSERT INTO billing_customers (account_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(account)
        .execute(&mut *tx)
        .await?;
    let (current, newest): (Option<String>, i64) = sqlx::query_as(
        "SELECT subscription_id, event_at FROM billing_customers
         WHERE account_id = $1 FOR UPDATE",
    )
    .bind(account)
    .fetch_one(&mut *tx)
    .await?;
    let active = kind != "customer.subscription.deleted"
        && matches!(sub["status"].as_str(), Some("active" | "trialing"));
    // Older than what is kept; "created" says the least of two events of one second.
    let stale = at < newest || (at == newest && kind == "customer.subscription.created");
    // The end of a subscription that is not the one in force takes nothing away.
    let other = !active && current.is_some_and(|current| current != id);
    if stale || other {
        return Ok(());
    }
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
    if active {
        sqlx::query(
            "INSERT INTO billing_entitlements (account_id, provider, plan, agent_runs)
             VALUES ($1, $2, 'plan', true) ON CONFLICT (account_id) DO UPDATE
                 SET provider = $2, plan = 'plan', agent_runs = true, updated_at = now()",
        )
        .bind(account)
        .bind(PROVIDER)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query("DELETE FROM billing_entitlements WHERE account_id = $1 AND provider = $2")
            .bind(account)
            .bind(PROVIDER)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(key: &str) -> Result<StripeConfig, &'static str> {
        StripeConfig::from_vars(&|name| {
            Some(match name {
                "STRIPE_SECRET_KEY" => key.to_string(),
                _ => "x".to_string(),
            })
        })
    }

    #[test]
    fn only_a_test_key_is_taken() {
        assert!(config("sk_test_abc").is_ok());
        assert!(config("rk_test_abc").is_ok());
        assert!(config("sk_live_abc").is_err());
        assert!(config("").is_err());
        assert!(!format!("{:?}", config("sk_test_abc")).contains("sk_test"));
    }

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
