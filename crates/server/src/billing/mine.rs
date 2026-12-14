//! A person's own plan, credits and storage, as every app shows them. Reading only: it names no
//! price and no page to pay on, so the Mac and phone apps can show it.
//!
//! Owns: `Mine`, `mine`, `GET /me/billing`.
//! Not allowed: showing another account's numbers, or anything that leads to a payment.
use super::{MICRO_PER_CREDIT, seat_workspace, storage, wallet};
use crate::billing_stripe;
use crate::{error::*, state::*};
use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize)]
pub struct Mine {
    /// Off: nothing is limited, and the other fields say nothing.
    pub enabled: bool,
    pub plan: bool,
    pub seat: bool,
    pub seat_workspace_id: Option<Uuid>,
    pub member_since: Option<i64>,
    /// What may still be spent, bought credit included, and the monthly allowance.
    pub credits_left: i64,
    pub monthly_credits: i64,
    pub storage_used_bytes: i64,
    /// `None`: no limit.
    pub storage_limit_bytes: Option<i64>,
}

pub async fn mine(st: &AppState, account: Uuid) -> sqlx::Result<Mine> {
    let enabled = st.cfg.billing.provider().is_some();
    let wallet = if enabled {
        wallet(st, account).await?
    } else {
        Default::default()
    };
    let seat_workspace_id = seat_workspace(st, account).await?;
    let (storage_used_bytes, storage_limit_bytes) = storage(st, account).await?;
    Ok(Mine {
        enabled,
        plan: wallet.plan,
        seat: seat_workspace_id.is_some(),
        seat_workspace_id,
        member_since: billing_stripe::member_since(st, account).await?,
        credits_left: wallet.left_micro().max(0) / MICRO_PER_CREDIT,
        monthly_credits: wallet.monthly_micro / MICRO_PER_CREDIT,
        storage_used_bytes,
        storage_limit_bytes,
    })
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/me/billing", get(read))
}

async fn read(State(st): State<AppState>, a: Authed) -> ApiResult<Json<Mine>> {
    // What a person pays for is for their own apps, not for a key or an agent of theirs.
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to see your plan"));
    }
    Ok(Json(mine(&st, a.account_id).await?))
}
