//! Stripe, in test mode only: the pages where a person pays (hosted by Stripe, so no card data
//! reaches this server) and the signed events that say what was paid.
//!
//! A person has one running subscription at most (`one_plan`); a workspace may have one with
//! seats (`team`).
//!
//! An event is applied once, in one transaction with its id, and events of live mode are refused.
//! Events arrive in any order: subscription news older than what is kept is ignored.
//!
//! A deleted account is charged no more: its subscriptions are queued in the transaction that
//! deletes it and cancelled until the provider confirms, so a provider that is down neither
//! blocks the deletion nor gets the cancellation lost.
//!
//! Events can be lost for good: once a night what Stripe lists is compared with what is kept here
//! (`reconcile`).
//!
//! Owns: `StripeConfig`, `Purchase`, `checkout`, `portal`, `close_account`, `cancel_due`,
//! `reconcile`, and
//! what `webhook` and `store` do for them: tables `billing_customers`, `billing_events`,
//! `billing_closed`, `billing_cancellations`, `billing_entitlements`, `billing_payments`,
//! `billing_invoices`, `billing_teams`, `billing_seats`,
//! bought credit in `ai_wallets`. Depends on: `billing`.
//! Not allowed: SQL (`store`); a live key; sending Stripe a person's name, or any address but the
//! email of a person buying for themselves, to fill in their payment page; logging an event's
//! body.
mod one_plan;
mod reconcile;
mod store;
pub mod team;
mod team_events;
mod team_store;
mod webhook;

pub use reconcile::{Report, reconcile, reconcile_within};
pub use webhook::routes;

use crate::billing::BillingConfig;
use crate::{error::*, state::AppState};
use axum::http::{Method, StatusCode, header};
use serde_json::Value as J;
use sqlx::PgConnection;
use std::time::Duration;
use uuid::Uuid;

pub const PROVIDER: &str = "stripe";
const API: &str = "https://api.stripe.com";
const TIMEOUT: Duration = Duration::from_secs(15);
/// The oldest API version that takes Managed Payments.
const MANAGED_API_VERSION: &str = "2025-03-31.basil";
/// Whether Stripe is the seller on a payment page.
const MANAGED: &str = "managed_payments[enabled]";
/// How many queued cancellations one pass takes.
const PASS: i64 = 20;

#[derive(Clone, PartialEq, Eq)]
pub struct StripeConfig {
    pub secret_key: String,
    pub webhook_secret: String,
    /// The price ids of the monthly plan and of one credit pack.
    pub price_plan: String,
    pub price_pack: String,
    /// The price id of one seat of a team plan, per month. Unset: no team plans are sold.
    pub price_seat: Option<String>,
    /// What a person outside the EU pays, sold through Stripe Managed Payments: Stripe is the
    /// seller and handles sales tax. Unset: everyone buys alike.
    pub outside_eu: Option<OutsideEu>,
    /// `https://api.stripe.com`; tests point it at a stand-in.
    pub api_url: String,
}

/// The price ids for a buyer outside the EU. Both or neither: what such a person buys for
/// themselves is sold one way.
#[derive(Clone, PartialEq, Eq)]
pub struct OutsideEu {
    pub price_plan: String,
    pub price_pack: String,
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
        let set = |name: &str| {
            var(name)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let outside_eu = match (
            set("STRIPE_PRICE_PLAN_OUTSIDE_EU"),
            set("STRIPE_PRICE_CREDITS_OUTSIDE_EU"),
        ) {
            (Some(price_plan), Some(price_pack)) => Some(OutsideEu {
                price_plan,
                price_pack,
            }),
            (None, None) => None,
            _ => {
                return Err(
                    "set both STRIPE_PRICE_PLAN_OUTSIDE_EU and STRIPE_PRICE_CREDITS_OUTSIDE_EU, \
                     or neither",
                );
            }
        };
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
            price_seat: set("STRIPE_PRICE_SEAT"),
            outside_eu,
            api_url: API.into(),
        })
    }
}

/// What can be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purchase {
    /// `outside_eu`: the buyer says they live outside the European Union.
    Plan {
        outside_eu: bool,
    },
    Credits {
        outside_eu: bool,
    },
}

/// Where Stripe could be the seller, a page it must not be the seller on says so.
fn own_sale(stripe: &StripeConfig) -> Option<(&'static str, &'static str)> {
    let selling = stripe.outside_eu.is_some();
    selling.then_some((MANAGED, "false"))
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
    // Only the call that says who sells needs the newer version: the rest is read as before.
    if form.is_some_and(|form| form.iter().any(|(name, _)| *name == MANAGED)) {
        request = request.header("Stripe-Version", MANAGED_API_VERSION);
    }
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

/// What a person is told when Stripe did not answer as asked.
fn unreachable(path: &str, why: String) -> ApiError {
    tracing::warn!(why, path, "the payment provider did not answer as asked");
    ApiError(
        StatusCode::BAD_GATEWAY,
        "the payment provider could not be reached".into(),
    )
}

/// Post a form to Stripe and give the `url` of the page it made, and the page's id.
async fn page(
    st: &AppState,
    path: &str,
    form: &[(&str, &str)],
) -> ApiResult<(String, Option<String>)> {
    let stripe = config(st)?;
    let (status, answer) = call(st, stripe, Method::POST, path, Some(form))
        .await
        .map_err(|why| unreachable(path, why))?;
    match answer["url"].as_str() {
        Some(url) if status.is_success() => {
            Ok((url.to_string(), answer["id"].as_str().map(String::from)))
        }
        _ => Err(unreachable(path, format!("status {}", status.as_u16()))),
    }
}

/// What the Billing screen is told on arrival: Stripe's news of it may still be on the way.
const PAID: Option<&str> = Some("paid");
/// Credits or a team plan: the screen cannot see by the account's plan whether these are in.
const ADDED: Option<&str> = Some("added");
const FROM_PORTAL: Option<&str> = Some("portal");

/// Where Stripe's pages send people back: the Billing settings of the workspace `from`, or of
/// another of `account`'s when they are not in it.
async fn billing_screen(
    st: &AppState,
    account: Uuid,
    from: Option<Uuid>,
    news: Option<&str>,
) -> ApiResult<String> {
    let base = st.cfg.public_url.trim_end_matches('/');
    let Some(slug) = store::slug(&st.pg, account, from).await? else {
        return Ok(format!("{base}/app/"));
    };
    let query = news.map_or_else(String::new, |news| format!("?billing={news}"));
    Ok(format!("{base}/app/{slug}/settings/billing{query}"))
}

/// The email to fill in on a payment page that has no customer yet. Not an Apple relay address:
/// it forwards only the mail of senders known to Apple, so receipts would be lost.
async fn buyer_email(st: &AppState, account: Uuid) -> ApiResult<Option<String>> {
    let email = store::email(&st.pg, account).await?;
    Ok(email.filter(|e| !e.ends_with("@privaterelay.appleid.com")))
}

/// The address of Stripe's page where `account` pays for `what`. `from`: the workspace they
/// are in, to come back to.
pub async fn checkout(
    st: &AppState,
    account: Uuid,
    what: Purchase,
    from: Option<Uuid>,
) -> ApiResult<String> {
    let stripe = config(st)?;
    let plan = matches!(what, Purchase::Plan { .. });
    if plan && crate::billing::wallet(st, account).await?.plan {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "you have the plan already".into(),
        ));
    }
    if let Purchase::Plan { outside_eu } = what {
        return one_plan::open(st, stripe, account, outside_eu, from).await;
    }
    Ok(open_page(st, stripe, account, what, from).await?.0)
}

/// Make the page where `account` pays for `what`: its address and id.
async fn open_page(
    st: &AppState,
    stripe: &StripeConfig,
    account: Uuid,
    what: Purchase,
    from: Option<Uuid>,
) -> ApiResult<(String, Option<String>)> {
    let news = match what {
        Purchase::Plan { .. } => PAID,
        Purchase::Credits { .. } => ADDED,
    };
    let done = billing_screen(st, account, from, news).await?;
    let cancelled = billing_screen(st, account, from, None).await?;
    let id = account.to_string();
    let credits = st.cfg.quotas.pack_credits.to_string();
    let customer = store::customer(&st.pg, account).await?;
    let mut form = vec![
        ("client_reference_id", id.as_str()),
        ("success_url", done.as_str()),
        ("cancel_url", cancelled.as_str()),
        ("line_items[0][quantity]", "1"),
    ];
    // What a person outside the EU buys for themselves is what Stripe sells itself.
    let prices = stripe.outside_eu.as_ref();
    let outside = match what {
        Purchase::Plan { outside_eu: true } => prices.map(|p| p.price_plan.as_str()),
        Purchase::Credits { outside_eu: true } => prices.map(|p| p.price_pack.as_str()),
        _ => None,
    };
    match outside {
        // Stripe chooses the payment methods and refuses a list of them.
        Some(_) => form.push((MANAGED, "true")),
        None => {
            form.push(("payment_method_types[0]", "card"));
            form.extend(own_sale(stripe));
        }
    }
    match what {
        Purchase::Plan { .. } => form.extend([
            ("mode", "subscription"),
            (
                "line_items[0][price]",
                outside.unwrap_or(&stripe.price_plan),
            ),
            ("subscription_data[metadata][account_id]", id.as_str()),
        ]),
        Purchase::Credits { .. } => form.extend([
            ("mode", "payment"),
            (
                "line_items[0][price]",
                outside.unwrap_or(&stripe.price_pack),
            ),
            ("metadata[credits]", credits.as_str()),
        ]),
    }
    // Kept on the subscription, so that its news says how it was bought.
    if matches!(what, Purchase::Plan { .. }) && outside.is_some() {
        form.push(("subscription_data[metadata][outside_eu]", "true"));
    }
    let email = match customer {
        Some(_) => None,
        None => buyer_email(st, account).await?,
    };
    if let Some(email) = &email {
        form.push(("customer_email", email.as_str()));
    }
    match &customer {
        Some(customer) => form.push(("customer", customer.as_str())),
        // A one-time payment makes no customer unless asked, and the portal needs one.
        None if matches!(what, Purchase::Credits { .. }) => {
            form.push(("customer_creation", "always"))
        }
        None => {}
    }
    page(st, "/v1/checkout/sessions", &form).await
}

/// The address of Stripe's page where `account` changes or cancels what it pays for.
pub async fn portal(st: &AppState, account: Uuid, from: Option<Uuid>) -> ApiResult<String> {
    config(st)?;
    let customer = store::customer(&st.pg, account)
        .await?
        .ok_or_else(|| ApiError::not_found("you have bought nothing here"))?;
    let back = billing_screen(st, account, from, FROM_PORTAL).await?;
    let form = [
        ("customer", customer.as_str()),
        ("return_url", back.as_str()),
    ];
    Ok(page(st, "/v1/billing_portal/sessions", &form).await?.0)
}

/// Whether `id` is a reference of the kind `prefix` names, safe to put in a path.
fn reference(id: &str, prefix: &str) -> bool {
    id.starts_with(prefix) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

async fn queue(tx: &mut PgConnection, target: Option<&str>) -> sqlx::Result<()> {
    let Some(target) = target.filter(|t| reference(t, "sub_") || reference(t, "cus_")) else {
        return Ok(());
    };
    store::enqueue(tx, target).await
}

/// Since when `account` has paid for the plan or held the seat that gives it (Unix seconds), the
/// earlier of the two. `None` when neither gives it now.
pub async fn member_since(st: &AppState, account: Uuid) -> sqlx::Result<Option<i64>> {
    if st.cfg.billing.provider() != Some(PROVIDER) {
        return Ok(None);
    }
    let own = store::own_since(&st.pg, account, PROVIDER).await?;
    let seat = team_store::seated_since(&st.pg, account).await?;
    Ok(own.into_iter().chain(seat).min())
}

/// Whether tax is added to the price of the plan `account` pays for: it bought it as a buyer
/// outside the EU.
pub async fn plan_taxed(st: &AppState, account: Uuid) -> sqlx::Result<bool> {
    if st.cfg.billing.provider() != Some(PROVIDER) {
        return Ok(false);
    }
    store::bought_outside_eu(&st.pg, account).await
}

/// The first step of the transaction that deletes `account`: note what the provider must stop
/// charging. A server that does not sell and never did writes nothing here.
pub async fn close_account(
    st: &AppState,
    tx: &mut PgConnection,
    account: Uuid,
) -> sqlx::Result<()> {
    // News of a payment that is being applied is waited for, and later news waits for this.
    store::lock_for_close(tx, account).await?;
    let known = store::bought(tx, account).await?;
    let selling = matches!(st.cfg.billing, BillingConfig::Stripe(_));
    if known.is_none() && !selling {
        return Ok(());
    }
    store::note_closed(tx, account).await?;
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
    let due = store::due(&st.pg, PASS).await?;
    for target in due {
        let done = if reference(&target, "cus_") {
            cancel_all(st, stripe, &target).await
        } else {
            cancel(st, stripe, &target).await
        };
        if let Err(why) = &done {
            tracing::warn!(why, target, "a subscription is not cancelled yet");
        }
        store::tried(&st.pg, &target, done.is_ok()).await?;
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
    fn nothing_is_sold_by_stripe_unless_a_price_outside_the_eu_is_set() {
        let prices = |plan: Option<&str>, pack: Option<&str>| {
            StripeConfig::from_vars(&|name| match name {
                "STRIPE_PRICE_PLAN_OUTSIDE_EU" => plan.map(String::from),
                "STRIPE_PRICE_CREDITS_OUTSIDE_EU" => pack.map(String::from),
                "STRIPE_SECRET_KEY" => Some("sk_test_abc".to_string()),
                _ => Some("x".to_string()),
            })
            .map(|config| config.outside_eu.map(|p| (p.price_plan, p.price_pack)))
        };
        assert_eq!(prices(None, None), Ok(None));
        assert_eq!(prices(Some(" "), None), Ok(None));
        let both = Some(("plan_out".to_string(), "pack_out".to_string()));
        assert_eq!(prices(Some("plan_out"), Some("pack_out")), Ok(both));
        // One without the other would sell the same person two ways.
        assert!(prices(Some("plan_out"), None).is_err());
        assert!(prices(None, Some("pack_out")).is_err());
    }
}
