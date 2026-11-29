//! The settings of a workspace's connections (owners and admins signed in as themselves) and the
//! connect flow: the person is sent to GitHub with a value that works once, and what the browser
//! brings back is checked with GitHub before anything is kept.
//!
//! Owns: `GET /workspaces/{id}/integrations/github`, `POST .../connect`,
//! `POST .../{connection}/sync`, `DELETE .../{connection}`,
//! `GET /api/web/integrations/github/callback`. Tables: `connections`, `connect_states`.
//! Not allowed: keeping anything the browser claims, or a person's token.
use super::contract::sync;
use super::outbox::enqueue_sync;
use super::schedule::{Facts, Health};
use crate::web::WebAuth;
use crate::{admin::require_admin, error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, post},
};
use connectors::{ConnectReturn, ConnectionRef, ConnectorError, ConnectorGateway, Provider};
use serde::Deserialize;
use serde_json::{Value as J, json};
use std::sync::Arc;
use uuid::Uuid;

/// A connect flow must come back within this long.
const STATE_MINUTES: i32 = 10;
/// Work this old still waiting for Temporal shows as delayed.
const DELAYED_AFTER_SECS: i64 = 60;

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces/{id}/integrations/github", get(status))
        .route("/workspaces/{id}/integrations/github/connect", post(begin))
        .route(
            "/workspaces/{id}/integrations/github/{connection}/sync",
            post(sync_now),
        )
        .route(
            "/workspaces/{id}/integrations/github/{connection}",
            delete(disconnect),
        )
}

pub fn browser_routes() -> Router<AppState> {
    Router::new().route("/api/web/integrations/github/callback", get(callback))
}

/// A person who administers the workspace: tokens made for scripts and agents may not.
async fn allow(st: &AppState, a: &Authed, ws: Uuid, write: bool) -> ApiResult<()> {
    require_admin(st, a, ws, write).await?;
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to manage connections"));
    }
    Ok(())
}

fn github(st: &AppState) -> ApiResult<Arc<dyn ConnectorGateway>> {
    st.integrations.github.clone().ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "this server has no GitHub App (see deploy/README.md)".into(),
        )
    })
}

async fn status(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let rows = sqlx::query!(
        r#"SELECT id, account, problem,
                  revoked_at IS NOT NULL AS "revoked!",
                  (extract(epoch FROM now()) * 1000)::bigint AS "now!",
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM signed_at) * 1000)::bigint AS "signed?",
                  (extract(epoch FROM unannounced_at) * 1000)::bigint AS "unannounced?",
                  (extract(epoch FROM degraded_at) * 1000)::bigint AS "degraded?",
                  (extract(epoch FROM changed_at) * 1000)::bigint AS "changed?",
                  (extract(epoch FROM synced_at) * 1000)::bigint AS "synced?",
                  (extract(epoch FROM next_sync_at) * 1000)::bigint AS "next?",
                  ARRAY(SELECT stream FROM connection_streams s
                        WHERE s.connection_id = c.id ORDER BY stream) AS "repositories!"
           FROM connections c
           WHERE workspace_id = $1 AND provider = 'github'
           ORDER BY created_at"#,
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    let delayed = sqlx::query_scalar!(
        r#"SELECT (extract(epoch FROM min(o.created_at)) * 1000)::bigint AS "since?"
           FROM workflow_outbox o
           WHERE o.workflow_id IN (SELECT 'sync/' || id FROM connections WHERE workspace_id = $1)
             AND o.created_at < now() - make_interval(secs => $2)"#,
        ws,
        DELAYED_AFTER_SECS as f64
    )
    .fetch_one(&st.pg)
    .await?;
    let connections: Vec<J> = rows
        .iter()
        .map(|c| {
            let facts = Facts {
                now: c.now,
                signed: c.signed,
                unannounced: c.unannounced,
                degraded: c.degraded,
                changed: c.changed,
            };
            let health = match facts.health(&st.cfg.sync_times) {
                Health::Healthy => "healthy",
                Health::Unproven => "unproven",
                Health::Failing => "failing",
            };
            json!({
                "id": c.id,
                "account": c.account,
                "created_at": c.created,
                "revoked": c.revoked,
                "health": health,
                "synced_at": c.synced,
                "next_sync_at": c.next,
                "changed_at": c.changed,
                "problem": c.problem,
                "repositories": c.repositories,
            })
        })
        .collect();
    let teams = if connections.is_empty() {
        vec![]
    } else {
        crate::github::teams_with_rules(&st, ws).await?
    };
    Ok(Json(json!({
        "configured": st.integrations.github.is_some(),
        "background": st.integrations.temporal.is_some(),
        "connections": connections,
        "delayed_since": delayed,
        "teams": teams,
    })))
}

/// Where to send the person, with the value that must come back.
async fn begin(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let github = github(&st)?;
    let state = new_token("ghc");
    sqlx::query!("DELETE FROM connect_states WHERE expires_at < now()")
        .execute(&st.pg)
        .await?;
    sqlx::query!(
        "INSERT INTO connect_states (state_hash, workspace_id, account_id, provider, expires_at)
         VALUES ($1, $2, $3, 'github', now() + make_interval(mins => $4))",
        hash_token(&state),
        ws,
        a.account_id,
        STATE_MINUTES
    )
    .execute(&st.pg)
    .await?;
    let url = github.begin_connect(&state).map_err(ApiError::internal)?;
    Ok(Json(json!({ "url": url })))
}

#[derive(Deserialize)]
struct Back {
    #[serde(default)]
    code: String,
    #[serde(default)]
    installation_id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    setup_action: String,
}

/// Back to the settings page of `slug`, saying how it went.
fn settings(st: &AppState, slug: &str, outcome: &str, say: &str) -> Response {
    let say: String = url::form_urlencoded::byte_serialize(say.as_bytes()).collect();
    let base = &st.cfg.public_url;
    Redirect::to(&format!(
        "{base}/app/{slug}/settings/github?{outcome}={say}"
    ))
    .into_response()
}

/// GitHub sends the browser here after the person agreed.
async fn callback(
    State(st): State<AppState>,
    session: ApiResult<WebAuth>,
    Query(back): Query<Back>,
) -> ApiResult<Response> {
    let WebAuth(a) = session.map_err(|_| {
        ApiError(
            StatusCode::UNAUTHORIZED,
            "sign in to Tracklet in this browser, then connect again from Settings".into(),
        )
    })?;
    let github = github(&st)?;
    // The value works once, for the person it was made for, for a few minutes.
    let began = sqlx::query!(
        "DELETE FROM connect_states
         WHERE state_hash = $1 AND account_id = $2 AND provider = 'github' AND expires_at > now()
         RETURNING workspace_id",
        hash_token(&back.state),
        a.account_id
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| ApiError::bad("this link has expired or was used: connect again"))?;
    let ws = began.workspace_id;
    // Rights are read again: they may have changed since the flow began.
    allow(&st, &a, ws, true).await?;
    let slug = sqlx::query_scalar!(
        "SELECT slug FROM workspaces_index WHERE workspace_id = $1",
        ws
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| ApiError::not_found("no such workspace"))?;
    if back.setup_action == "request" {
        let say = "GitHub asked the organization's owner to approve: connect again afterwards";
        return Ok(settings(&st, &slug, "problem", say));
    }
    let returned = ConnectReturn {
        code: back.code,
        claimed_id: back.installation_id,
    };
    let connected = match github.finish_connect(&returned).await {
        Ok(connected) => connected,
        Err(e @ (ConnectorError::Refused(_) | ConnectorError::NotFound)) => {
            tracing::warn!(%ws, account = %a.account_id, error = %e, "connect refused");
            return Ok(settings(&st, &slug, "problem", &e.to_string()));
        }
        Err(e) => {
            tracing::warn!(%ws, error = %e, "connect failed");
            let say = "GitHub could not be asked: try again in a moment";
            return Ok(settings(&st, &slug, "problem", say));
        }
    };
    let mut tx = st.pg.begin().await?;
    let kept = sqlx::query_scalar!(
        "INSERT INTO connections (id, workspace_id, provider, external_id, account, created_by)
         VALUES ($1, $2, 'github', $3, $4, $5)
         ON CONFLICT (provider, external_id) DO UPDATE
             SET account = $4, revoked_at = NULL
             WHERE connections.workspace_id = $2
         RETURNING id",
        Uuid::now_v7(),
        ws,
        connected.connection.external_id,
        connected.account,
        a.account_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(id) = kept else {
        let say = "that installation is connected to another workspace";
        return Ok(settings(&st, &slug, "problem", say));
    };
    enqueue_sync(&mut tx, id, sync::SYNC_NOW).await?;
    tx.commit().await?;
    tracing::info!(%ws, account = %a.account_id, connection = %id, "GitHub App connected");
    Ok(settings(&st, &slug, "connected", &connected.account))
}

fn missing() -> ApiError {
    ApiError::not_found("no such connection")
}

async fn sync_now(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, connection)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let mut tx = st.pg.begin().await?;
    sqlx::query_scalar!(
        "SELECT id FROM connections WHERE id = $1 AND workspace_id = $2",
        connection,
        ws
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(missing)?;
    enqueue_sync(&mut tx, connection, sync::SYNC_NOW).await?;
    tx.commit().await?;
    Ok(Json(json!({ "asked": true })))
}

/// Remove the app from the account and forget the connection. Links already on issues stay.
async fn disconnect(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, connection)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, true).await?;
    let external_id = sqlx::query_scalar!(
        "SELECT external_id FROM connections WHERE id = $1 AND workspace_id = $2",
        connection,
        ws
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(missing)?;
    // GitHub is asked first: while it cannot be reached the connection stays, to be tried again.
    // Without an app on this server there is nobody to ask.
    if let Some(github) = &st.integrations.github {
        let r = ConnectionRef {
            provider: Provider::Github,
            external_id,
        };
        match github.disconnect(&r).await {
            Ok(()) | Err(ConnectorError::Revoked | ConnectorError::NotFound) => {}
            Err(e) => {
                tracing::warn!(%ws, error = %e, "could not remove the app");
                return Err(ApiError(
                    StatusCode::BAD_GATEWAY,
                    "GitHub could not be asked to remove the app: try again".into(),
                ));
            }
        }
    }
    let mut tx = st.pg.begin().await?;
    enqueue_sync(&mut tx, connection, sync::STOP).await?;
    sqlx::query!("DELETE FROM connections WHERE id = $1", connection)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    tracing::info!(%ws, account = %a.account_id, %connection, "GitHub App disconnected");
    Ok(Json(json!({ "disconnected": true })))
}
