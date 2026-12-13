//! The nightly comparison with Stripe, for the news that never arrived: what Stripe lists is
//! applied by the same code as its events, so an event that comes late changes nothing twice.
//!
//! A repair gives what was paid for. It takes the plan away only for a subscription Stripe says
//! is over or unpaid, and nothing is judged from a list that did not arrive whole. A team's
//! payment that Stripe is still retrying is only noted: its seats stay.
//!
//! Owns: `reconcile`, `reconcile_within`, `Report`. Depends on: `webhook::apply`, `store`, `team_store`. Not allowed:
//! SQL; changing anything at Stripe; logging an address or what Stripe sent.
use super::one_plan::ask;
use super::team_store;
use super::{StripeConfig, reference, store, webhook};
use crate::billing::BillingConfig;
use crate::integrations::alerts;
use crate::state::AppState;
use axum::http::Method;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// Longer than this and a run is stuck. Under the half hour between tries, so that one that
/// hangs every time stays noted for the operator.
const LIMIT: Duration = Duration::from_secs(20 * 60);
/// How far back paid checkout pages are looked at, for credit whose news was lost.
const PAGES_SINCE_SECS: i64 = 35 * 24 * 3600;
/// A list longer than this many pages of a hundred is not believed to end.
const MOST_PAGES: usize = 1_000;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The people, workspaces and payments something was put right for.
    pub repaired: u32,
    /// Something could not be asked or applied: run again.
    pub failed: bool,
}

/// What is kept of an owner's plan.
#[derive(Default, PartialEq, Eq, sqlx::FromRow)]
pub(super) struct Kept {
    /// The subscription in force.
    pub current: Option<String>,
    /// Whether it gives the plan, or a workspace its seats.
    pub access: bool,
    /// All that a repair may change, to tell whether it did.
    pub state: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Person(Uuid),
    Workspace(Uuid),
}

/// Put right what Stripe's lost events left wrong. Nothing on a server that does not sell
/// through Stripe.
pub async fn reconcile(st: &AppState) -> Report {
    reconcile_within(st, LIMIT).await
}

/// `reconcile`, given up as failed when it takes longer than `limit`.
pub async fn reconcile_within(st: &AppState, limit: Duration) -> Report {
    let mut report = Report::default();
    let BillingConfig::Stripe(stripe) = &st.cfg.billing else {
        return report;
    };
    // What is not finished is left for the next run: each repair stands on its own.
    let pass = async {
        subscriptions(st, stripe, &mut report).await;
        credit(st, stripe, &mut report).await;
    };
    if tokio::time::timeout(limit, pass).await.is_err() {
        tracing::warn!("the comparison with Stripe did not finish in time");
        report.failed = true;
    }
    if report.failed
        && let Err(e) = alerts::note(&st.pg, alerts::PAYMENTS_UNCHECKED).await
    {
        tracing::warn!(
            ?e,
            "the failed comparison could not be noted for the operator"
        );
    }
    report
}

fn unix_now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Every item of the list at `path`, or `None` when any page of it did not arrive.
async fn all(st: &AppState, stripe: &StripeConfig, path: &str) -> Option<Vec<J>> {
    let mut found = vec![];
    let mut after = String::new();
    for _ in 0..MOST_PAGES {
        let page = format!("{path}&limit=100{after}");
        let mut answer = ask(st, stripe, Method::GET, &page).await.ok()??;
        let more = answer["has_more"].as_bool()?;
        let J::Array(data) = answer["data"].take() else {
            return None;
        };
        found.extend(data);
        if !more {
            return Some(found);
        }
        let last = found.last()?["id"].as_str()?;
        if !reference(last, "") {
            return None;
        }
        after = format!("&starting_after={last}");
    }
    None
}

fn runs(sub: &J) -> bool {
    matches!(sub["status"].as_str(), Some("active" | "trialing"))
}

fn over_or_unpaid(sub: &J) -> bool {
    matches!(
        sub["status"].as_str(),
        Some("canceled" | "incomplete_expired" | "unpaid")
    )
}

/// An event such as Stripe would have sent of `object`, as it was at `at`.
fn event(at: i64, object: &J) -> J {
    json!({ "created": at, "data": { "object": object } })
}

async fn subscriptions(st: &AppState, stripe: &StripeConfig, report: &mut Report) {
    // Events made from now on are newer than what is listed, and are applied over it.
    let asked = unix_now();
    let Some(listed) = all(st, stripe, "/v1/subscriptions?status=all").await else {
        tracing::warn!("Stripe's subscriptions could not all be listed: none was compared");
        report.failed = true;
        return;
    };
    let mut owners: BTreeMap<Owner, Vec<J>> = BTreeMap::new();
    for sub in listed {
        match owner(st, &sub).await {
            Ok(Some(owner)) => owners.entry(owner).or_default().push(sub),
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(error = %e, "a subscription could not be compared");
                report.failed = true;
            }
        }
    }
    for (owner, subs) in owners {
        match compare(st, stripe, owner, &subs, asked).await {
            Ok(true) => report.repaired += 1,
            Ok(false) => {}
            Err(why) => {
                tracing::warn!(?owner, why, "a subscription could not be compared");
                report.failed = true;
            }
        }
    }
}

/// Whose a subscription is: the workspace or account it names, else its customer's here.
async fn owner(st: &AppState, sub: &J) -> sqlx::Result<Option<Owner>> {
    let named = |key: &str| {
        let id = sub["metadata"][key].as_str();
        id.and_then(|id| Uuid::parse_str(id).ok())
    };
    if let Some(ws) = named("workspace_id") {
        return Ok(Some(Owner::Workspace(ws)));
    }
    if let Some(account) = named("account_id") {
        return Ok(Some(Owner::Person(account)));
    }
    let mut conn = st.pg.acquire().await?;
    let customer = sub["customer"].as_str();
    if let Some(ws) = team_store::owner_of(&mut conn, customer).await? {
        return Ok(Some(Owner::Workspace(ws)));
    }
    let account = store::owner_of(&mut conn, customer).await?;
    Ok(account.map(Owner::Person))
}

/// Apply what Stripe lists of one owner's subscriptions. True when that changed something.
async fn compare(
    st: &AppState,
    stripe: &StripeConfig,
    owner: Owner,
    subs: &[J],
    asked: i64,
) -> Result<bool, String> {
    let failed = |e: sqlx::Error| e.to_string();
    let kept = kept(st, owner).await.map_err(failed)?;
    let current = subs
        .iter()
        .find(|s| kept.current.as_deref().is_some_and(|c| s["id"] == c));
    let mut told = vec![];
    // One that is neither running nor over (a payment being retried) takes nothing away here.
    if let Some(sub) = current.filter(|s| !kept.access || runs(s) || over_or_unpaid(s)) {
        told.push(sub);
    }
    if !current.is_some_and(runs) {
        let newest = subs
            .iter()
            .filter(|s| runs(s))
            .max_by_key(|s| s["created"].as_i64());
        told.extend(newest);
    }
    // A lost news of a failed payment. Applying it whole would cut the seats early.
    let owing = current
        .filter(|s| kept.access && s["status"] == "past_due")
        .and_then(|s| s["id"].as_str());
    if told.is_empty() && owing.is_none() {
        return Ok(false);
    }
    // Asked before the transaction, which holds rows that events wait for.
    let mut paid = vec![];
    for sub in told.iter().filter(|s| runs(s)) {
        paid.extend(invoices(st, stripe, sub).await?);
    }

    let mut tx = st.pg.begin().await.map_err(failed)?;
    let quotas = &st.cfg.quotas;
    for sub in &told {
        let kind = match sub["status"].as_str() {
            Some("canceled" | "incomplete_expired") => "customer.subscription.deleted",
            _ => "customer.subscription.updated",
        };
        webhook::apply(&mut tx, quotas, kind, &event(asked, sub))
            .await
            .map_err(failed)?;
    }
    for (invoice, payments) in &paid {
        webhook::apply(&mut tx, quotas, "invoice.paid", &event(asked, invoice))
            .await
            .map_err(failed)?;
        for payment in payments {
            let news = event(asked, payment);
            webhook::apply(&mut tx, quotas, "invoice_payment.paid", &news)
                .await
                .map_err(failed)?;
        }
    }
    if let (Owner::Workspace(ws), Some(subscription)) = (owner, owing) {
        team_store::keep_payment_failed(&mut tx, ws, subscription, asked)
            .await
            .map_err(failed)?;
    }
    let now = match owner {
        Owner::Person(account) => store::kept(&mut tx, account, super::PROVIDER).await,
        Owner::Workspace(ws) => team_store::kept(&mut tx, ws).await,
    }
    .map_err(failed)?;

    let Some(now) = now else {
        // Nobody here: at most the subscription of a deleted owner was queued to be cancelled.
        tx.commit().await.map_err(failed)?;
        return Ok(false);
    };
    let ended = current.is_some_and(over_or_unpaid);
    // Left as it was, so that the time of the last news does not move for nothing.
    if now.state == kept.state || (kept.access && !now.access && !ended) {
        tx.rollback().await.map_err(failed)?;
        return Ok(false);
    }
    tx.commit().await.map_err(failed)?;
    tracing::info!(
        ?owner,
        subscription = now.current,
        had_access = kept.access,
        has_access = now.access,
        "the comparison with Stripe repaired a plan"
    );
    Ok(true)
}

async fn kept(st: &AppState, owner: Owner) -> sqlx::Result<Kept> {
    let mut conn = st.pg.acquire().await?;
    let kept = match owner {
        Owner::Person(account) => store::kept(&mut conn, account, super::PROVIDER).await?,
        Owner::Workspace(ws) => team_store::kept(&mut conn, ws).await?,
    };
    Ok(kept.unwrap_or_default())
}

/// The paid invoices of a subscription, the oldest first, each with the payments that no event
/// told of: a chargeback finds its subscription through them.
async fn invoices(
    st: &AppState,
    stripe: &StripeConfig,
    sub: &J,
) -> Result<Vec<(J, Vec<J>)>, String> {
    let Some(id) = sub["id"].as_str().filter(|id| reference(id, "sub_")) else {
        return Ok(vec![]);
    };
    let path = format!("/v1/invoices?subscription={id}&status=paid");
    let listed = all(st, stripe, &path)
        .await
        .ok_or("its invoices could not all be listed")?;
    let mut paid = vec![];
    for invoice in listed.into_iter().rev() {
        let payments = payments(st, stripe, &invoice)
            .await
            .map_err(|e| e.to_string())?;
        paid.push((invoice, payments));
    }
    Ok(paid)
}

/// When they cannot be listed the plan is given all the same, and they are asked again the next
/// night.
async fn payments(st: &AppState, stripe: &StripeConfig, invoice: &J) -> sqlx::Result<Vec<J>> {
    let opens = matches!(
        invoice["billing_reason"].as_str(),
        Some("subscription_create" | "subscription_cycle")
    );
    let id = invoice["id"].as_str().filter(|id| reference(id, "in_"));
    // Older API versions name the payment on the invoice.
    let Some(id) = id.filter(|_| opens && invoice["payment_intent"].is_null()) else {
        return Ok(vec![]);
    };
    if store::invoice_has_payment(&st.pg, id).await? {
        return Ok(vec![]);
    }
    let path = format!("/v1/invoice_payments?invoice={id}&status=paid");
    let listed = all(st, stripe, &path).await;
    if listed.is_none() {
        tracing::warn!(
            invoice = id,
            "what paid an invoice could not be listed: a chargeback on it is not noticed yet"
        );
    }
    Ok(listed.unwrap_or_default())
}

/// Credit packs that were paid and never added.
async fn credit(st: &AppState, stripe: &StripeConfig, report: &mut Report) {
    let since = unix_now() - PAGES_SINCE_SECS;
    let path = format!("/v1/checkout/sessions?status=complete&created%5Bgte%5D={since}");
    let Some(sessions) = all(st, stripe, &path).await else {
        tracing::warn!("Stripe's payment pages could not all be listed: no credit was compared");
        report.failed = true;
        return;
    };
    for session in &sessions {
        if session["mode"] != "payment" || session["payment_status"] != "paid" {
            continue;
        }
        // Without a payment to remember it by, a pack could be added twice.
        let Some(intent) = session["payment_intent"].as_str() else {
            continue;
        };
        match add_pack(st, session, intent).await {
            Ok(true) => {
                tracing::info!(
                    payment = intent,
                    "the comparison with Stripe added paid credit"
                );
                report.repaired += 1;
            }
            Ok(false) => {}
            Err(e) => {
                tracing::warn!(error = %e, payment = intent, "a payment could not be compared");
                report.failed = true;
            }
        }
    }
}

async fn add_pack(st: &AppState, session: &J, intent: &str) -> sqlx::Result<bool> {
    let mut tx = st.pg.begin().await?;
    if store::granted(&mut tx, intent).await? {
        return Ok(false);
    }
    let news = event(unix_now(), session);
    webhook::apply(&mut tx, &st.cfg.quotas, "checkout.session.completed", &news).await?;
    let added = store::granted(&mut tx, intent).await?;
    tx.commit().await?;
    Ok(added)
}
