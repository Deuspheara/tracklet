//! One running subscription per person. A page to pay for the plan is opened only after Stripe
//! said that nothing of theirs runs, and the page before it can no longer be paid. One whose
//! payment failed leads to the billing portal instead.
//!
//! Owns: `open`, `running`. Depends on: `store`. Not allowed: cancelling anything.
use super::{Purchase, StripeConfig, call, open_page, reference, store, unreachable};
use crate::{error::*, state::AppState};
use axum::http::{Method, StatusCode};
use serde_json::Value as J;
use uuid::Uuid;

fn refused(why: &str) -> ApiError {
    ApiError(StatusCode::CONFLICT, why.into())
}

/// The address of a page to subscribe on, for an account with nothing running.
pub(super) async fn open(
    st: &AppState,
    stripe: &StripeConfig,
    account: Uuid,
    outside_eu: bool,
    from: Option<Uuid>,
) -> ApiResult<String> {
    // Two requests at once would each find nothing running.
    if !store::claim_checkout(&st.pg, account).await? {
        return Err(refused("a payment page is being opened: try again shortly"));
    }
    let kept = store::at_stripe(&st.pg, account).await?;
    let made = match running(st, stripe, kept).await {
        Ok(None) => open_page(st, stripe, account, Purchase::Plan { outside_eu }, from).await,
        // A payment failed: the portal is where it is put right.
        Ok(Some(state)) if matches!(state.as_str(), "past_due" | "unpaid") => {
            super::portal(st, account, from)
                .await
                .map(|url| (url, None))
        }
        Ok(Some(_)) => Err(refused(
            "you have a subscription already: change it on the billing portal",
        )),
        Err(e) => Err(e),
    };
    let session = made.as_ref().ok().and_then(|(_, id)| id.as_deref());
    store::release_checkout(&st.pg, account, session).await?;
    Ok(made?.0)
}

/// The state of a subscription of this account or workspace that runs, or may still come from an
/// open page. `kept`: its customer, subscription and last payment page.
pub(super) async fn running(
    st: &AppState,
    stripe: &StripeConfig,
    (customer, subscription, session): (Option<String>, Option<String>, Option<String>),
) -> ApiResult<Option<String>> {
    let state = |s: &J| s["status"].as_str().unwrap_or_default().to_string();
    let mut named = vec![subscription];
    // The page before is closed; one that was paid names its subscription.
    if let Some(id) = session.filter(|id| reference(id, "cs_")) {
        named.push(close(st, stripe, &id).await?);
    }
    for id in named.into_iter().flatten() {
        if reference(&id, "sub_") {
            let path = format!("/v1/subscriptions/{id}");
            let found = ask(st, stripe, Method::GET, &path).await?;
            if let Some(found) = found.filter(runs) {
                return Ok(Some(state(&found)));
            }
        }
    }
    if let Some(id) = customer.filter(|id| reference(id, "cus_")) {
        let path = format!("/v1/subscriptions?customer={id}&limit=100");
        if let Some(found) = ask(st, stripe, Method::GET, &path).await? {
            let data = found["data"].as_array();
            let data = data.ok_or_else(|| unreachable(&path, "no list".into()))?;
            if let Some(found) = data.iter().find(|s| runs(s)) {
                return Ok(Some(state(found)));
            }
        }
    }
    Ok(None)
}

/// Anything not over for good counts: unpaid and paused subscriptions can charge again.
fn runs(subscription: &J) -> bool {
    !matches!(
        subscription["status"].as_str(),
        Some("canceled" | "incomplete_expired")
    )
}

/// Expire a page. `Some`: it was paid already, and made this subscription.
async fn close(st: &AppState, stripe: &StripeConfig, id: &str) -> ApiResult<Option<String>> {
    let path = format!("/v1/checkout/sessions/{id}/expire");
    let (status, _) = call(st, stripe, Method::POST, &path, Some(&[]))
        .await
        .map_err(|why| unreachable(&path, why))?;
    if status.is_success() {
        return Ok(None);
    }
    // Refused: it is not open any more.
    let path = format!("/v1/checkout/sessions/{id}");
    let Some(session) = ask(st, stripe, Method::GET, &path).await? else {
        return Ok(None);
    };
    match session["status"].as_str() {
        Some("expired") => Ok(None),
        Some("complete") => Ok(session["subscription"].as_str().map(String::from)),
        _ => Err(unreachable(&path, "the page could not be closed".into())),
    }
}

/// What Stripe says at `path`; `None` when it knows nothing by that name.
pub(super) async fn ask(
    st: &AppState,
    stripe: &StripeConfig,
    method: Method,
    path: &str,
) -> ApiResult<Option<J>> {
    let (status, answer) = call(st, stripe, method, path, None)
        .await
        .map_err(|why| unreachable(path, why))?;
    if status.is_success() {
        return Ok(Some(answer));
    }
    if answer["error"]["code"] == "resource_missing" {
        return Ok(None);
    }
    Err(unreachable(path, format!("status {}", status.as_u16())))
}
