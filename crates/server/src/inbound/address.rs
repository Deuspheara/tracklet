//! A team's inbound address, for its admins.
//!
//! Owns: `admin_routes`. Not allowed: SQL (`store`), or reading mails.
use super::{random_text, store};
use crate::admin::require_admin;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use model::ModelKind;
use serde_json::{Value as J, json};
use sync_server::Store;
use uuid::Uuid;

pub fn admin_routes() -> Router<AppState> {
    Router::new().route(
        "/workspaces/{ws}/teams/{team}/inbound-address",
        get(show).post(rotate).delete(remove),
    )
}

/// What a team's admins see of its address.
async fn shown(st: &AppState, ws: Uuid, team: Uuid) -> ApiResult<J> {
    let Some(cfg) = &st.cfg.inbound_mail else {
        return Ok(json!({ "enabled": false, "address": null, "refused_last_30_days": 0 }));
    };
    let local = store::address(&st.pg, ws, team).await?;
    let refused = store::refused(&st.pg, ws, team).await?;
    Ok(json!({
        "enabled": true,
        "address": local.map(|l| format!("{l}@{}", cfg.domain)),
        "refused_last_30_days": refused,
    }))
}

async fn the_team(st: &AppState, ws: Uuid, team: Uuid) -> ApiResult<model::Row> {
    st.store
        .get(ws, ModelKind::Team, team)
        .await?
        .ok_or_else(|| ApiError::not_found("team not found"))
}

/// `GET /workspaces/{ws}/teams/{team}/inbound-address`: the team's address, if any (admins).
async fn show(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, false).await?;
    the_team(&st, ws, team).await?;
    Ok(Json(shown(&st, ws, team).await?))
}

/// A new local part for the team whose key is `key`: readable, and not guessable.
fn new_local(key: &str) -> String {
    let key: String = key
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect::<String>()
        .to_ascii_lowercase();
    format!(
        "{}{}{}",
        key,
        if key.is_empty() { "" } else { "-" },
        random_text(12)
    )
}

/// `POST /workspaces/{ws}/teams/{team}/inbound-address`: a new address; the old one stops working.
async fn rotate(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, true).await?;
    if st.cfg.inbound_mail.is_none() {
        return Err(ApiError::not_found(
            "issues from email are not set up on this server",
        ));
    }
    let row = the_team(&st, ws, team).await?;
    store::set_address(&st.pg, ws, team, &new_local(row.str("key"))).await?;
    Ok(Json(shown(&st, ws, team).await?))
}

/// `DELETE /workspaces/{ws}/teams/{team}/inbound-address`: mail to the team is no longer taken.
async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, team)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, true).await?;
    store::remove_address(&st.pg, ws, team).await?;
    Ok(Json(shown(&st, ws, team).await?))
}
