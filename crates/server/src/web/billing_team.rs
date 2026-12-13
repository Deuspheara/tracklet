//! A workspace's team plan: how many seats it has, who holds them, and the way to Stripe's
//! pages. Web screens only, and for the workspace's admins only.
//!
//! Owns: `billing/team/{workspace_id}` and what is under it. Depends on: `billing_stripe::team`.
//! Not allowed: answering anyone but an admin of the workspace named.
use super::billing::PaymentPage;
use super::common::ErrorBody;
use super::session::WebAuth;
use crate::billing_stripe::team;
use crate::{authz, error::*, state::AppState};
use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(team_status))
        .routes(routes!(team_checkout))
        .routes(routes!(team_portal))
        .routes(routes!(team_set_seats))
        .routes(routes!(team_give_seat, team_take_seat))
}

async fn admin(st: &AppState, ws: Uuid, account: Uuid) -> ApiResult<()> {
    let role = crate::admin::role_in_workspace(st, ws, account).await?;
    if !authz::is_admin(role) {
        return Err(ApiError::forbidden("admins only"));
    }
    Ok(())
}

#[derive(Serialize, ToSchema)]
pub struct TeamBillingStatus {
    /// Whether this server sells team plans.
    pub sells: bool,
    /// Whether the workspace has a team plan now.
    pub running: bool,
    /// A payment of the team's subscription failed (past due or unpaid): no seat counts until
    /// it is paid, on the team's portal. False again once it is paid or the plan is cancelled.
    pub payment_failed: bool,
    pub seats: i32,
    /// The seats paid for in this period. Above `seats` after lowering: going back to it is free,
    /// and it must be set before adding more. Below `seats`: a charge is not confirmed yet.
    pub paid_seats: i32,
    /// When the paid period ends (Unix seconds); absent until the first payment is confirmed.
    pub paid_until: Option<i64>,
    /// The members who hold a seat.
    pub holders: Vec<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct Seats {
    /// From 1 to 1000.
    pub seats: i32,
}

#[derive(Serialize, ToSchema)]
pub struct SeatsChange {
    /// Where the charge for more seats must still be confirmed; until then the number is the
    /// old one. Absent: the change is made.
    pub pay_url: Option<String>,
}

/// The workspace's team plan.
#[utoipa::path(get, path = "/billing/team/{workspace_id}", operation_id = "billingTeam",
    params(("workspace_id" = Uuid, Path)),
    responses((status = 200, body = TeamBillingStatus), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn team_status(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<TeamBillingStatus>> {
    admin(&st, ws, a.account_id).await?;
    let found = team::overview(&st, ws).await?;
    Ok(Json(TeamBillingStatus {
        sells: found.sells,
        running: found.running,
        payment_failed: found.payment_failed,
        seats: found.seats,
        paid_seats: found.paid_seats,
        paid_until: found.paid_until,
        holders: found.holders,
    }))
}

/// Start paying for a team plan, on the provider's page.
#[utoipa::path(post, path = "/billing/team/{workspace_id}/checkout", operation_id = "billingTeamCheckout",
    params(("workspace_id" = Uuid, Path)), request_body = Seats,
    responses((status = 200, body = PaymentPage), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn team_checkout(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(ws): Path<Uuid>,
    Json(b): Json<Seats>,
) -> ApiResult<Json<PaymentPage>> {
    admin(&st, ws, a.account_id).await?;
    let url = team::checkout(&st, ws, a.account_id, b.seats).await?;
    Ok(Json(PaymentPage { url }))
}

/// Change the payment method, read invoices or cancel, on the provider's page.
#[utoipa::path(post, path = "/billing/team/{workspace_id}/portal", operation_id = "billingTeamPortal",
    params(("workspace_id" = Uuid, Path)),
    responses((status = 200, body = PaymentPage), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn team_portal(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<PaymentPage>> {
    admin(&st, ws, a.account_id).await?;
    let url = team::portal(&st, ws, a.account_id).await?;
    Ok(Json(PaymentPage { url }))
}

/// Change the number of seats. More seats are charged at once.
#[utoipa::path(put, path = "/billing/team/{workspace_id}/seats", operation_id = "billingTeamSeats",
    params(("workspace_id" = Uuid, Path)), request_body = Seats,
    responses((status = 200, body = SeatsChange), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn team_set_seats(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path(ws): Path<Uuid>,
    Json(b): Json<Seats>,
) -> ApiResult<Json<SeatsChange>> {
    admin(&st, ws, a.account_id).await?;
    let pay_url = team::set_quantity(&st, ws, b.seats).await?;
    Ok(Json(SeatsChange { pay_url }))
}

/// Give a member a seat.
#[utoipa::path(put, path = "/billing/team/{workspace_id}/seats/{account_id}", operation_id = "billingTeamGiveSeat",
    params(("workspace_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    responses((status = 200), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody)))]
async fn team_give_seat(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path((ws, member)): Path<(Uuid, Uuid)>,
) -> ApiResult<()> {
    admin(&st, ws, a.account_id).await?;
    team::give(&st, ws, member).await
}

/// Take a member's seat back.
#[utoipa::path(delete, path = "/billing/team/{workspace_id}/seats/{account_id}", operation_id = "billingTeamTakeSeat",
    params(("workspace_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    responses((status = 200), (status = 403, body = ErrorBody)))]
async fn team_take_seat(
    State(st): State<AppState>,
    WebAuth(a): WebAuth,
    Path((ws, member)): Path<(Uuid, Uuid)>,
) -> ApiResult<()> {
    admin(&st, ws, a.account_id).await?;
    team::take(&st, ws, member).await
}
