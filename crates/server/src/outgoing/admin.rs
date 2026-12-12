//! Registering webhooks (owners and admins signed in as themselves): list with how deliveries
//! go, add (the answer is the only place the secret appears), change, a new secret, a test
//! delivery and removal.
//!
//! Owns: `GET|POST /workspaces/{id}/webhooks`, `PUT|DELETE .../webhooks/{hook}`,
//! `POST .../webhooks/{hook}/secret`, `POST .../webhooks/{hook}/test`.
//! Not allowed: returning a secret anywhere but in the answer that created it.
use super::{EVENTS, address, queue, secret_of, store};
use crate::{admin::require_admin, error::*, github::secret, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value as J, json};
use sqlx::{Row as _, postgres::PgRow};
use sync_server::Store;
use uuid::Uuid;

/// Most webhooks one workspace may register.
const MOST: i64 = 20;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces/{id}/webhooks", get(list).post(add))
        .route(
            "/workspaces/{id}/webhooks/{hook}",
            put(change).delete(remove),
        )
        .route("/workspaces/{id}/webhooks/{hook}/secret", post(rotate))
        .route("/workspaces/{id}/webhooks/{hook}/test", post(test))
}

/// A person who administers the workspace: tokens made for scripts and agents may not.
async fn allow(st: &AppState, a: &Authed, ws: Uuid, write: bool) -> ApiResult<()> {
    require_admin(st, a, ws, write).await?;
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to manage webhooks"));
    }
    Ok(())
}

pub(super) fn server_key(st: &AppState) -> ApiResult<&str> {
    st.cfg.secret_key.as_deref().ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "the server has no SECRET_KEY (at least 32 random characters)".into(),
        )
    })
}

fn unknown() -> ApiError {
    ApiError::not_found("no such webhook")
}

fn checked_url(st: &AppState, url: &str) -> ApiResult<String> {
    let url = address::check(url.trim(), st.cfg.webhook_allow_private).map_err(ApiError::bad)?;
    Ok(url.into())
}

pub(super) fn checked_events(events: &[String]) -> ApiResult<Vec<String>> {
    let known: Vec<String> = EVENTS
        .iter()
        .filter(|e| events.iter().any(|w| w == *e))
        .map(|e| e.to_string())
        .collect();
    if known.is_empty() || events.iter().any(|w| !EVENTS.contains(&w.as_str())) {
        return Err(ApiError::bad(
            "`events` takes one or more of: issue, comment, project",
        ));
    }
    Ok(known)
}

/// `GET`: every webhook with its latest delivery and how many wait or were given up.
async fn list(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let hooks = store::registered(&st.pg, ws).await?;
    let mut out = vec![];
    for h in hooks {
        out.push(shown(&st, ws, &h).await?);
    }
    Ok(Json(json!({
        "configured": st.cfg.secret_key.is_some(),
        "webhooks": out,
    })))
}

/// One webhook as the settings list shows it.
async fn shown(st: &AppState, ws: Uuid, h: &PgRow) -> ApiResult<J> {
    let sending = queue::admin_groups(st, ws, h.get("created_by"))
        .await
        .map_err(ApiError::internal)?
        .is_some();
    let outcome: Option<String> = h.get("outcome");
    let latest = outcome.map(|outcome| {
        json!({
            "outcome": outcome,
            "at": h.get::<Option<i64>, _>("at"),
            "ok": h.get::<Option<bool>, _>("ok"),
        })
    });
    Ok(json!({
        "id": h.get::<Uuid, _>("id"),
        "url": h.get::<String, _>("url"),
        "events": h.get::<Vec<String>, _>("events"),
        "enabled": h.get::<bool, _>("enabled"),
        "created_at": h.get::<i64, _>("created_at"),
        // Nothing is sent once its creator stops administering the workspace.
        "creator_is_admin": sending,
        "waiting": h.get::<i64, _>("waiting"),
        "failed": h.get::<i64, _>("failed"),
        "latest": latest,
    }))
}

#[derive(Deserialize)]
struct New {
    url: String,
    events: Vec<String>,
}

/// `POST`: register an address. It hears of changes made from now on.
async fn add(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(new): Json<New>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let key = server_key(&st)?;
    let (url, events) = (checked_url(&st, &new.url)?, checked_events(&new.events)?);
    let user = st.ctx_for(&a, ws).await?.user_id;
    if store::count_registered(&st.pg, ws).await? >= MOST {
        return Err(ApiError::bad(format!(
            "a workspace has at most {MOST} webhooks"
        )));
    }
    let (id, salt) = (Uuid::new_v4(), secret::new_salt());
    let from = st
        .store
        .last_sync_id(ws)
        .await
        .map_err(ApiError::internal)?;
    let stored = store::New {
        id,
        workspace: ws,
        url: &url,
        events: &events,
        salt: &salt,
        by: user,
        created_at: st.engine.clock.now_ms(),
        cursor: from,
    };
    store::register(&st.pg, stored).await?;
    tracing::info!(%ws, account = %a.account_id, webhook = %id, "webhook registered");
    Ok(Json(json!({
        "id": id, "url": url, "events": events,
        "secret": secret_of(key, ws, id, &salt),
    })))
}

#[derive(Deserialize)]
struct Change {
    url: Option<String>,
    events: Option<Vec<String>>,
    enabled: Option<bool>,
}

/// `PUT`: change the address or what it hears, turn it off or on. Turned on again it hears of
/// changes from then on, not of what happened meanwhile.
async fn change(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
    Json(c): Json<Change>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let url = c.url.as_deref().map(|u| checked_url(&st, u)).transpose()?;
    let events = c.events.as_deref().map(checked_events).transpose()?;
    let from = st
        .store
        .last_sync_id(ws)
        .await
        .map_err(ApiError::internal)?;
    let change = store::Change {
        url,
        events,
        enabled: c.enabled,
        cursor: from,
    };
    if !store::change(&st.pg, ws, id, change).await? {
        return Err(unknown());
    }
    Ok(Json(json!({ "changed": true })))
}

/// `DELETE`: it is forgotten, with its deliveries.
async fn remove(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    if !store::remove(&st.pg, ws, id).await? {
        return Err(unknown());
    }
    tracing::info!(%ws, account = %a.account_id, webhook = %id, "webhook removed");
    Ok(Json(json!({ "removed": true })))
}

/// `POST .../secret`: deliveries are signed with a new secret from now on.
async fn rotate(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let key = server_key(&st)?;
    let salt = secret::new_salt();
    if !store::resalt(&st.pg, ws, id, &salt).await? {
        return Err(unknown());
    }
    tracing::info!(%ws, account = %a.account_id, webhook = %id, "webhook secret replaced");
    Ok(Json(json!({ "secret": secret_of(key, ws, id, &salt) })))
}

/// `POST .../test`: queue a "ping" so the receiver can be checked.
async fn test(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    if !store::is_on(&st.pg, ws, id).await?.ok_or_else(unknown)? {
        return Err(ApiError::bad("turn the webhook on to test it"));
    }
    let (delivery, now) = (Uuid::now_v7(), st.engine.clock.now_ms());
    let body = json!({
        "id": delivery, "event": "ping", "workspace_id": ws, "created_at": now,
    });
    store::queue_ping(&st.pg, delivery, id, body.to_string(), now).await?;
    Ok(Json(json!({ "queued": delivery })))
}
