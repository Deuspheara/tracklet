//! A person's own credits and storage, and the way to Stripe's pages. Web screens only: the
//! phone apps show nothing of it and sell nothing.
//!
//! Owns: `GET billing`, `POST billing/checkout`, `POST billing/portal`. Depends on:
//! `crate::billing`, `billing_stripe`. Not allowed: showing another account's numbers.
use super::common::ErrorBody;
use super::session::WebAuth;
use crate::billing::{self, BillingConfig, MICRO_PER_CREDIT};
use crate::billing_stripe::{self, Purchase};
use crate::{error::*, state::AppState};
use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(billing_status))
        .routes(routes!(billing_checkout))
        .routes(routes!(billing_portal))
}

#[derive(Serialize, ToSchema)]
pub struct BillingStatus {
    /// Off: nothing is limited and nothing is sold, and the other fields say nothing.
    pub enabled: bool,
    /// Whether this server can take a payment.
    pub sells: bool,
    /// Whether the plan is sold another way to a person outside the EU: the buyer is asked where
    /// they live, and told that tax is added there.
    pub sells_outside_eu: bool,
    pub plan: bool,
    /// The person pays for the plan as a buyer outside the EU: tax is added to its price.
    pub plan_taxed: bool,
    /// A workspace gives this person a seat: the plan needs no payment of theirs.
    pub seat: bool,
    /// The workspace whose seat that is; null without a seat. With seats in several workspaces,
    /// the one in use now.
    pub seat_workspace_id: Option<Uuid>,
    /// Unix seconds: the start of the first paid period of the person's current subscription, or
    /// when the seat they hold was given, the earlier of the two. Null when not paying.
    pub member_since: Option<i64>,
    /// AI credits that may still be spent, and the monthly allowance.
    pub credits_left: i64,
    pub monthly_credits: i64,
    pub storage_used_bytes: i64,
    /// Absent: no limit.
    pub storage_limit_bytes: Option<i64>,
}

/// Your AI credits and storage.
#[utoipa::path(get, path = "/billing", operation_id = "billingStatus",
    responses((status = 200, body = BillingStatus), (status = 401, body = ErrorBody)))]
async fn billing_status(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
) -> ApiResult<Json<BillingStatus>> {
    let enabled = st.cfg.billing.provider().is_some();
    let wallet = if enabled {
        billing::wallet(&st, a.account_id).await?
    } else {
        Default::default()
    };
    let seat_workspace_id = billing::seat_workspace(&st, a.account_id).await?;
    let (storage_used_bytes, storage_limit_bytes) = billing::storage(&st, a.account_id).await?;
    Ok(Json(BillingStatus {
        enabled,
        sells: matches!(st.cfg.billing, BillingConfig::Stripe(_)),
        sells_outside_eu: matches!(
            &st.cfg.billing,
            BillingConfig::Stripe(stripe) if stripe.outside_eu.is_some()
        ),
        plan: wallet.plan,
        plan_taxed: billing_stripe::plan_taxed(&st, a.account_id).await?,
        seat: seat_workspace_id.is_some(),
        seat_workspace_id,
        member_since: billing_stripe::member_since(&st, a.account_id).await?,
        credits_left: wallet.left_micro().max(0) / MICRO_PER_CREDIT,
        monthly_credits: wallet.monthly_micro / MICRO_PER_CREDIT,
        storage_used_bytes,
        storage_limit_bytes,
    }))
}

#[derive(Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Product {
    /// The monthly plan: more AI and storage.
    Plan,
    /// One pack of AI credits.
    Credits,
}

#[derive(Deserialize, ToSchema)]
pub struct Checkout {
    pub product: Product,
    /// The buyer says they live outside the European Union.
    #[serde(default)]
    pub outside_eu: bool,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct From {
    /// The workspace the person is in: the provider's page brings them back to its Billing
    /// settings. Absent, or not theirs: another of theirs.
    pub workspace: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct PaymentPage {
    /// Where to send the browser.
    pub url: String,
}

/// Start paying for the plan or a pack of credits, on the provider's page.
#[utoipa::path(post, path = "/billing/checkout", operation_id = "billingCheckout",
    params(From), request_body = Checkout,
    responses((status = 200, body = PaymentPage), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn billing_checkout(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Query(from): Query<From>,
    Json(b): Json<Checkout>,
) -> ApiResult<Json<PaymentPage>> {
    let what = match b.product {
        Product::Plan => Purchase::Plan {
            outside_eu: b.outside_eu,
        },
        Product::Credits => Purchase::Credits {
            outside_eu: b.outside_eu,
        },
    };
    let url = billing_stripe::checkout(&st, a.account_id, what, from.workspace).await?;
    Ok(Json(PaymentPage { url }))
}

/// Change or cancel what you pay for, on the provider's page.
#[utoipa::path(post, path = "/billing/portal", operation_id = "billingPortal",
    params(From),
    responses((status = 200, body = PaymentPage), (status = 404, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn billing_portal(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Query(from): Query<From>,
) -> ApiResult<Json<PaymentPage>> {
    let url = billing_stripe::portal(&st, a.account_id, from.workspace).await?;
    Ok(Json(PaymentPage { url }))
}
