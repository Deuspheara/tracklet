//! What a person allowed connected apps: their grants with what each may do and has done, for
//! Settings → Connected apps in the web and desktop apps.
//!
//! Owns: `ConnectedApp`, `AppChange`, `list`, `changes`. Queries: `store`.
//! Not allowed: another person's grants.
use super::{clients::shown_domain, store};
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

/// The apps `account` connected, in `workspace` or everywhere, newest first.
pub async fn list(
    st: &AppState,
    account: Uuid,
    workspace: Option<Uuid>,
) -> sqlx::Result<Vec<ConnectedApp>> {
    let rows = store::connected(&st.pg, account, workspace).await?;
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
    let ws = store::grant_workspace(&st.pg, grant, account).await?;
    let Some(ws) = ws else { return Ok(None) };
    let rows = store::grant_changes(&st.pg, ws, grant).await?;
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
