//! What a person allowed connected apps: their grants with what each may do and has done, for
//! Settings → Connected apps in the web and desktop apps.
//!
//! Owns: `ConnectedApp`, `AppChange`, `list`, `changes`. Reads: `oauth_grants`,
//! `oauth_clients`, `change_origins`, `sync_actions`, `webhooks`.
//! Not allowed: another person's grants.
use super::clients::shown_domain;
use crate::state::AppState;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// One app a person connected to one workspace.
#[derive(Serialize, ToSchema)]
pub struct ConnectedApp {
    /// The grant's id: what is revoked.
    pub id: Uuid,
    pub name: String,
    /// Where its codes go (its redirect address's host); absent for an app on a device.
    pub domain: Option<String>,
    /// `ours`, `metadata` or `dynamic` (unverified).
    pub registration: String,
    /// `automation` (writes like a key) or `assistant` (writes wait for the agent rules).
    pub kind: String,
    pub workspace_id: Uuid,
    pub scopes: Vec<String>,
    /// Ms since the epoch.
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    /// Changes it made in the last 30 days.
    pub changes: i64,
    /// Webhook subscriptions it holds.
    pub webhooks: i64,
}

/// One change an app made.
#[derive(Serialize, ToSchema)]
pub struct AppChange {
    /// What changed: `issue`, `comment`, `project`, …
    pub model: String,
    pub model_id: Uuid,
    /// `create`, `update`, `delete`, `archive` or `unarchive`.
    pub action: String,
    /// Ms since the epoch.
    pub at: i64,
}

type Row = (
    Uuid,
    String,
    Vec<String>,
    String,
    String,
    Uuid,
    String,
    i64,
    Option<i64>,
    i64,
    i64,
);

/// The apps `account` connected, in `workspace` or everywhere, newest first.
pub async fn list(
    st: &AppState,
    account: Uuid,
    workspace: Option<Uuid>,
) -> sqlx::Result<Vec<ConnectedApp>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT g.id, c.name, c.redirect_uris, c.registration, g.kind, g.workspace_id, g.scopes,
                (extract(epoch FROM g.created_at) * 1000)::bigint,
                (extract(epoch FROM g.last_used_at) * 1000)::bigint,
                (SELECT count(*) FROM change_origins o
                 WHERE o.grant_id = g.id AND o.at > now() - interval '30 days'),
                (SELECT count(*) FROM webhooks w WHERE w.grant_id = g.id)
         FROM oauth_grants g JOIN oauth_clients c ON c.client_id = g.client_id
         WHERE g.account_id = $1 AND ($2::uuid IS NULL OR g.workspace_id = $2)
         ORDER BY g.created_at DESC",
    )
    .bind(account)
    .bind(workspace)
    .fetch_all(&st.pg)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                name,
                redirects,
                registration,
                kind,
                ws,
                scopes,
                created,
                used,
                changes,
                hooks,
            )| {
                ConnectedApp {
                    id,
                    name,
                    // With several addresses, the first https one says best who it is.
                    domain: redirects.iter().find_map(|r| shown_domain(r)),
                    registration,
                    kind,
                    workspace_id: ws,
                    scopes: scopes.split_whitespace().map(str::to_string).collect(),
                    created_at: created,
                    last_used_at: used,
                    changes,
                    webhooks: hooks,
                }
            },
        )
        .collect())
}

/// As `sync_actions.action` stores it (`sync_server::pg`).
fn action_name(a: i16) -> &'static str {
    match a {
        0 => "create",
        1 => "update",
        2 => "delete",
        3 => "archive",
        4 => "unarchive",
        _ => "change",
    }
}

/// The latest changes grant `grant` of `account` made, newest first. `None` when it is not
/// theirs.
pub async fn changes(
    st: &AppState,
    account: Uuid,
    grant: Uuid,
) -> sqlx::Result<Option<Vec<AppChange>>> {
    let ws: Option<Uuid> = sqlx::query_scalar(
        "SELECT workspace_id FROM oauth_grants WHERE id = $1 AND account_id = $2",
    )
    .bind(grant)
    .bind(account)
    .fetch_optional(&st.pg)
    .await?;
    let Some(ws) = ws else { return Ok(None) };
    let rows: Vec<(String, Uuid, i16, i64)> = sqlx::query_as(
        "SELECT s.model, s.model_id, s.action, s.created_at
         FROM (SELECT tx_id, sync_id FROM change_origins
               WHERE workspace_id = $1 AND grant_id = $2 AND sync_id IS NOT NULL
               ORDER BY at DESC LIMIT 20) o
         JOIN sync_actions s ON s.workspace_id = $1 AND s.tx_id = o.tx_id
              AND s.sync_id BETWEEN o.sync_id - 500 AND o.sync_id
         WHERE s.action <> 5
         ORDER BY s.sync_id DESC LIMIT 50",
    )
    .bind(ws)
    .bind(grant)
    .fetch_all(&st.pg)
    .await?;
    Ok(Some(
        rows.into_iter()
            .map(|(model, model_id, action, at)| AppChange {
                model: model.to_ascii_lowercase(),
                model_id,
                action: action_name(action).into(),
                at,
            })
            .collect(),
    ))
}

/// The desktop app's routes (sessions only): `GET /me/connected-apps`,
/// `DELETE /me/connected-apps/{id}`.
pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{delete, get};
    axum::Router::new()
        .route("/me/connected-apps", get(list_mine))
        .route("/me/connected-apps/{id}", delete(revoke_mine))
}

fn signed_in(a: &crate::state::Authed) -> crate::error::ApiResult<()> {
    if a.kind != "session" {
        return Err(crate::error::ApiError::forbidden(
            "sign in to manage connected apps",
        ));
    }
    Ok(())
}

async fn list_mine(
    axum::extract::State(st): axum::extract::State<AppState>,
    a: crate::state::Authed,
) -> crate::error::ApiResult<axum::Json<serde_json::Value>> {
    signed_in(&a)?;
    let apps = list(&st, a.account_id, a.workspace_lock).await?;
    Ok(axum::Json(serde_json::json!({ "apps": apps })))
}

async fn revoke_mine(
    axum::extract::State(st): axum::extract::State<AppState>,
    a: crate::state::Authed,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> crate::error::ApiResult<axum::Json<serde_json::Value>> {
    signed_in(&a)?;
    if !super::revoke_grant(&st, a.account_id, id).await? {
        return Err(crate::error::ApiError::not_found("no such app"));
    }
    Ok(axum::Json(serde_json::json!({ "revoked": true })))
}
