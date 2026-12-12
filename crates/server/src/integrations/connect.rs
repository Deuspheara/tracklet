//! The settings of a workspace's connections (owners and admins signed in as themselves) and the
//! connect flow: the person is sent to the provider with a value that works once, and what the
//! browser brings back is checked with the provider before anything is kept. Any registered
//! connector, named in the address; `github` keeps the addresses and answers it always had.
//!
//! Connectors that sign in with OAuth hand over tokens: they go to the vault in the transaction
//! that keeps the connection (ADR 0031), and each flow has its own PKCE verifier, kept with its
//! state.
//!
//! A connector may also take a token a person made at the provider (GitLab's read-only personal
//! access token, when no GitLab application may be registered): `POST .../token` checks it with
//! the provider and keeps it in the vault the same way, with no flow and no browser.
//!
//! Owns: `GET /workspaces/{id}/integrations/{provider}`, `POST .../connect`, `POST .../token`,
//! `POST .../{connection}/sync`, `DELETE .../{connection}`,
//! `GET /api/web/integrations/{provider}/callback`. Parts: `overview` (the settings page),
//! `flow` (the sign-in), `token` (a pasted token), `existing` (sync, disconnect, release),
//! `store` (the queries of `connections` and `connect_states`).
//! Not allowed: keeping anything the browser claims, or a token anywhere but the vault.
mod existing;
mod flow;
mod overview;
pub(super) mod store;
mod token;

pub use existing::release;
pub use token::connect_with_token;

use super::Entry;
use crate::web::WebAuth;
use crate::{admin::require_admin, error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, post},
};
use connectors::{Connect, Provider};
use flow::Outcome;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces/{id}/integrations/{provider}", get(status))
        .route(
            "/workspaces/{id}/integrations/{provider}/connect",
            post(begin),
        )
        .route(
            "/workspaces/{id}/integrations/{provider}/token",
            post(with_token),
        )
        .route(
            "/workspaces/{id}/integrations/{provider}/{connection}/sync",
            post(sync_now),
        )
        .route(
            "/workspaces/{id}/integrations/{provider}/{connection}",
            delete(disconnect),
        )
}

pub fn browser_routes() -> Router<AppState> {
    Router::new().route("/api/web/integrations/{provider}/callback", get(callback))
}

/// A person who administers the workspace: tokens made for scripts and agents may not.
pub async fn allow(st: &AppState, a: &Authed, ws: Uuid, write: bool) -> ApiResult<()> {
    require_admin(st, a, ws, write).await?;
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to manage connections"));
    }
    Ok(())
}

/// How the connector signs in here, or why it cannot.
fn connecting(entry: &Entry) -> ApiResult<Arc<dyn Connect>> {
    entry.connector.connect.clone().ok_or_else(|| {
        let name = entry.connector.description().name;
        let why = if entry.connector.id() == Provider::Github.name() {
            "this server has no GitHub App (see deploy/README.md)".to_string()
        } else {
            format!("this server has no settings for {name}")
        };
        ApiError(StatusCode::CONFLICT, why)
    })
}

async fn status(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider)): Path<(Uuid, String)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let entry = st.integrations.find(&provider)?;
    overview::overview(&st, entry, ws, &provider)
        .await
        .map(Json)
}

/// Where to send the person, with the value that must come back.
async fn begin(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider)): Path<(Uuid, String)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let entry = st.integrations.find(&provider)?;
    let connect = connecting(entry)?;
    let url = flow::begin(&st, connect.as_ref(), a.account_id, ws, &provider).await?;
    Ok(Json(json!({ "url": url })))
}

/// Back to the connector's settings page of `slug`, saying how it went: its own page when it has
/// one (`/settings/github`), else the connection screen.
fn settings(st: &AppState, entry: &Entry, slug: &str, outcome: &str, say: &str) -> Response {
    let say: String = url::form_urlencoded::byte_serialize(say.as_bytes()).collect();
    let base = &st.cfg.public_url;
    let page = match entry.connector.description().page {
        Some(page) => page.to_string(),
        None => format!("connections/{}", entry.connector.id()),
    };
    Redirect::to(&format!(
        "{base}/app/{slug}/settings/{page}?{outcome}={say}"
    ))
    .into_response()
}

/// The provider sends the browser here after the person agreed.
async fn callback(
    State(st): State<AppState>,
    Path(provider): Path<String>,
    session: ApiResult<WebAuth>,
    Query(query): Query<BTreeMap<String, String>>,
) -> ApiResult<Response> {
    let entry = st.integrations.find(&provider)?;
    let WebAuth(a) = session.map_err(|_| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            "sign in to Tracklet in this browser, then connect again from Settings".into(),
        )
    })?;
    let connect = connecting(entry)?;
    let state = query.get("state").map(String::as_str).unwrap_or_default();
    let claimed = flow::claim(&st, state, a.account_id, &provider).await?;
    let ws = claimed.workspace;
    // Rights are read again: they may have changed since the flow began.
    allow(&st, &a, ws, true).await?;
    let slug = store::slug(&st.pg, ws)
        .await?
        .ok_or_else(|| ApiError::not_found("no such workspace"))?;
    let connect = connect.as_ref();
    let by = a.account_id;
    let done = flow::finish(&st, entry, connect, by, claimed, &provider, &query).await?;
    Ok(match done {
        Outcome::Problem(say) => settings(&st, entry, &slug, "problem", &say),
        Outcome::Connected(account) => settings(&st, entry, &slug, "connected", &account),
    })
}

#[derive(serde::Deserialize)]
struct TokenBody {
    token: String,
}

/// Connect with a token made at the provider: `{"token": "..."}`. Answers the connection's id
/// and the account the token acts as. The token is never answered or logged.
async fn with_token(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider)): Path<(Uuid, String)>,
    Json(body): Json<TokenBody>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let (id, account) = connect_with_token(&st, ws, &provider, a.account_id, &body.token).await?;
    Ok(Json(json!({ "connection": id, "account": account })))
}

async fn sync_now(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider, connection)): Path<(Uuid, String, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    st.integrations.find(&provider)?;
    existing::sync_now(&st, ws, &provider, connection).await?;
    Ok(Json(json!({ "asked": true })))
}

/// Remove the app from the account and forget the connection. Links already on issues stay.
async fn disconnect(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, provider, connection)): Path<(Uuid, String, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let entry = st.integrations.find(&provider)?;
    existing::disconnect(&st, entry, ws, &provider, connection, a.account_id).await?;
    Ok(Json(json!({ "disconnected": true })))
}
