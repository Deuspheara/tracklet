//! People linked to Slack (ADR 0032, section 3): only by Sign in with Slack started in Tracklet by
//! the person, signed in, for a Slack workspace connected to theirs. A link is used only while
//! its account is still a member of the workspace.
//!
//! Owns: `start`, `callback`, `unlink`, `person`, `linked`, `person_routes` (the same for the
//! desktop: `GET, PUT /workspaces/{id}/chat/slack`, `POST, DELETE .../chat/slack/link`).
//! `store`: the queries (`chat_identities`, `connect_states`). `finish`: what `callback` does.
//! Not allowed: linking from anything Slack sends (a command, an address), or by email.
use super::Linked;
use crate::error::*;
use crate::state::*;
use crate::web::WebAuth;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
    routing::{get, post},
};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use uuid::Uuid;

mod finish;
mod store;

pub(crate) use store::{connection_of, linked, member, unlink};

/// A person's own Slack settings, for the desktop (the web and phones use `/api/web`).
pub fn person_routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces/{id}/chat/slack", get(mine).put(set_mine))
        .route(
            "/workspaces/{id}/chat/slack/link",
            post(begin).delete(forget),
        )
}

/// A member signed in as themselves: tokens for scripts and agents link no one.
async fn signed_in(st: &AppState, a: &Authed, ws: Uuid) -> ApiResult<()> {
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to link a chat account"));
    }
    st.ctx_for(a, ws).await?;
    Ok(())
}

async fn mine(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    signed_in(&st, &a, ws).await?;
    let available = st.integrations.slack.is_some() && connection_of(&st, ws).await?.is_some();
    let account = linked(&st, ws, a.account_id).await?.filter(|_| available);
    let kinds = super::notify::kinds(&st, ws, a.account_id).await?;
    Ok(Json(json!({
        "available": available,
        "linked": account.is_some(),
        "account": account,
        "kinds": kinds,
    })))
}

async fn set_mine(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(b): Json<J>,
) -> ApiResult<Json<J>> {
    signed_in(&st, &a, ws).await?;
    let kinds = b["kinds"]
        .as_i64()
        .ok_or_else(|| ApiError::bad("`kinds` is a number"))?;
    super::notify::set_kinds(&st, ws, a.account_id, kinds).await?;
    mine(State(st), a, Path(ws)).await
}

async fn begin(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    signed_in(&st, &a, ws).await?;
    Ok(Json(json!({ "url": start(&st, ws, a.account_id).await? })))
}

async fn forget(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    signed_in(&st, &a, ws).await?;
    unlink(&st, ws, a.account_id).await?;
    Ok(Json(json!({ "unlinked": true })))
}

/// The Tracklet account Slack user `user` of `linked` acts as, while it is a member.
pub(crate) async fn person(st: &AppState, linked: &Linked, user: &str) -> Option<Uuid> {
    let account = store::account_of(&st.pg, linked.id, user).await?;
    match member(st, linked.ws, account).await {
        Ok(true) => Some(account),
        Ok(false) => {
            // They left: the link is no longer anyone's.
            store::forget(&st.pg, linked.id, account).await;
            None
        }
        Err(_) => None,
    }
}

/// Where to send `account`, signed in, to link their Slack account in `ws`.
pub(crate) async fn start(st: &AppState, ws: Uuid, account: Uuid) -> ApiResult<String> {
    let slack = st
        .integrations
        .slack
        .clone()
        .ok_or_else(|| ApiError(StatusCode::CONFLICT, "this server has no Slack app".into()))?;
    let (connection, team) = connection_of(st, ws).await?.ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "Slack is not connected to this workspace".into(),
        )
    })?;
    let state = new_token("slk");
    let nonce = new_token("n");
    store::begin(&st.pg, &state, ws, account, &nonce, connection).await?;
    connectors::slack::identity::authorize_url(slack.settings(), &state, &nonce, &team)
        .map_err(ApiError::internal)
}

/// Slack sends the browser back here after the person signed in with Slack.
pub(crate) async fn callback(
    State(st): State<AppState>,
    session: ApiResult<WebAuth>,
    Query(query): Query<BTreeMap<String, String>>,
) -> ApiResult<Response> {
    let WebAuth(a) = session.map_err(|_| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            "sign in to Tracklet in this browser, then link Slack again".into(),
        )
    })?;
    finish::finish(&st, a.account_id, &query).await
}
