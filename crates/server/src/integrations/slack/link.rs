//! People linked to Slack (ADR 0032, section 3): only by Sign in with Slack started in Tracklet by
//! the person, signed in, for a Slack workspace connected to theirs. A link is used only while
//! its account is still a member of the workspace.
//!
//! Owns: `start`, `callback`, `unlink`, `person`, `linked`, `person_routes` (the same for the
//! desktop: `GET, PUT /workspaces/{id}/chat/slack`, `POST, DELETE .../chat/slack/link`). Tables:
//! `chat_identities`, `connect_states` (kind `slack_identity`).
//! Not allowed: linking from anything Slack sends (a command, an address), or by email.
use super::Linked;
use crate::error::*;
use crate::state::*;
use crate::web::WebAuth;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use uuid::Uuid;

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

/// The kind of connect value that links a person.
const KIND: &str = "slack_identity";
const STATE_MINUTES: i32 = 10;

/// Whether `account` is (still) a member of `ws`.
pub(crate) async fn member(st: &AppState, ws: Uuid, account: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM workspace_members WHERE workspace_id = $1 AND account_id = $2)",
    )
    .bind(ws)
    .bind(account)
    .fetch_one(&st.pg)
    .await
}

/// The Tracklet account Slack user `user` of `linked` acts as, while it is a member.
pub(crate) async fn person(st: &AppState, linked: &Linked, user: &str) -> Option<Uuid> {
    let account: Option<Uuid> = sqlx::query_scalar(
        "SELECT account_id FROM chat_identities WHERE connection_id = $1 AND external_user = $2",
    )
    .bind(linked.id)
    .bind(user)
    .fetch_optional(&st.pg)
    .await
    .ok()
    .flatten();
    let account = account?;
    match member(st, linked.ws, account).await {
        Ok(true) => Some(account),
        Ok(false) => {
            // They left: the link is no longer anyone's.
            let _ = sqlx::query(
                "DELETE FROM chat_identities WHERE connection_id = $1 AND account_id = $2",
            )
            .bind(linked.id)
            .bind(account)
            .execute(&st.pg)
            .await;
            None
        }
        Err(_) => None,
    }
}

/// The Slack account `account` linked in `ws`, by name, when there is one.
pub(crate) async fn linked(st: &AppState, ws: Uuid, account: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT i.name FROM chat_identities i
         JOIN connections c ON c.id = i.connection_id AND c.revoked_at IS NULL
         WHERE i.workspace_id = $1 AND i.account_id = $2
         ORDER BY i.created_at DESC LIMIT 1",
    )
    .bind(ws)
    .bind(account)
    .fetch_optional(&st.pg)
    .await
}

/// The live Slack connection of `ws` people link to (the first made).
pub(crate) async fn connection_of(st: &AppState, ws: Uuid) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "SELECT id, external_id FROM connections
         WHERE workspace_id = $1 AND provider = 'slack' AND revoked_at IS NULL
         ORDER BY created_at LIMIT 1",
    )
    .bind(ws)
    .fetch_optional(&st.pg)
    .await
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
    sqlx::query("DELETE FROM connect_states WHERE expires_at < now()")
        .execute(&st.pg)
        .await?;
    sqlx::query(
        "INSERT INTO connect_states
             (state_hash, workspace_id, account_id, provider, expires_at, verifier, connection_id)
         VALUES ($1, $2, $3, $4, now() + make_interval(mins => $5), $6, $7)",
    )
    .bind(hash_token(&state))
    .bind(ws)
    .bind(account)
    .bind(KIND)
    .bind(STATE_MINUTES)
    .bind(&nonce)
    .bind(connection)
    .execute(&st.pg)
    .await?;
    connectors::slack::identity::authorize_url(slack.settings(), &state, &nonce, &team)
        .map_err(ApiError::internal)
}

/// Forget `account`'s Slack link in `ws`.
pub(crate) async fn unlink(st: &AppState, ws: Uuid, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM chat_identities WHERE workspace_id = $1 AND account_id = $2")
        .bind(ws)
        .bind(account)
        .execute(&st.pg)
        .await?;
    Ok(())
}

fn back(st: &AppState, slug: &str, outcome: &str, say: &str) -> Response {
    let say: String = url::form_urlencoded::byte_serialize(say.as_bytes()).collect();
    Redirect::to(&format!(
        "{}/app/{slug}/settings/notifications?slack_{outcome}={say}",
        st.cfg.public_url
    ))
    .into_response()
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
    let slack = st
        .integrations
        .slack
        .clone()
        .ok_or_else(|| ApiError::not_found("this server has no Slack app"))?;
    let state = query.get("state").map(String::as_str).unwrap_or_default();
    // Once, for the person it was made for, for a few minutes.
    let began: Option<(Uuid, Option<String>, Option<Uuid>)> = sqlx::query_as(
        "DELETE FROM connect_states
         WHERE state_hash = $1 AND account_id = $2 AND provider = $3 AND expires_at > now()
         RETURNING workspace_id, verifier, connection_id",
    )
    .bind(hash_token(state))
    .bind(a.account_id)
    .bind(KIND)
    .fetch_optional(&st.pg)
    .await?;
    let (ws, Some(nonce), Some(connection)) =
        began.ok_or_else(|| ApiError::bad("this link has expired or was used: link again"))?
    else {
        return Err(ApiError::bad(
            "this link has expired or was used: link again",
        ));
    };
    let slug: String =
        sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
            .bind(ws)
            .fetch_optional(&st.pg)
            .await?
            .ok_or_else(|| ApiError::not_found("no such workspace"))?;
    if !member(&st, ws, a.account_id).await? {
        return Err(ApiError::forbidden("you are no longer in this workspace"));
    }
    if query.contains_key("error") {
        return Ok(back(
            &st,
            &slug,
            "problem",
            "Slack did not confirm who you are",
        ));
    }
    let team: Option<String> = sqlx::query_scalar(
        "SELECT external_id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'slack' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(&st.pg)
    .await?;
    let Some(team) = team else {
        return Ok(back(&st, &slug, "problem", "Slack is no longer connected"));
    };
    let code = query.get("code").map(String::as_str).unwrap_or_default();
    let who = match slack.identify(code, &nonce).await {
        Ok(who) => who,
        Err(e) => {
            tracing::warn!(%ws, error = %e, "Slack sign-in refused");
            return Ok(back(
                &st,
                &slug,
                "problem",
                "Slack did not confirm who you are",
            ));
        }
    };
    if who.team != team {
        return Ok(back(
            &st,
            &slug,
            "problem",
            "that Slack account is in another Slack workspace than the one connected",
        ));
    }
    let now = st.engine.clock.now_ms();
    let mut tx = st.pg.begin().await?;
    // One Slack user per account, one account per Slack user: linking again replaces.
    sqlx::query(
        "DELETE FROM chat_identities
         WHERE connection_id = $1 AND (account_id = $2 OR external_user = $3)",
    )
    .bind(connection)
    .bind(a.account_id)
    .bind(&who.user)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO chat_identities
             (connection_id, external_user, account_id, workspace_id, name, upto)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(connection)
    .bind(&who.user)
    .bind(a.account_id)
    .bind(ws)
    .bind(&who.name)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::info!(%ws, account = %a.account_id, %connection, "Slack account linked");
    Ok(back(&st, &slug, "linked", &who.name))
}
