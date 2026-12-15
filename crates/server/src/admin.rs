//! Settings administration: list and revoke pending invitations and API / agent tokens.
//!
//! Invitations are admin/owner only. Tokens: admins and owners see and revoke every personal and
//! agent token of the workspace, other members only their own personal tokens. Secrets are never
//! returned by a list (only their hashes are stored); "copy invite link" issues a *new* secret and
//! invalidates the previous one.
mod store;

use crate::authz;
use crate::{error::*, mail::invite_link, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
};
use serde_json::{Value as J, json};
use sync_server::Scope;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    // `POST /workspaces/{id}/invitations` and `.../tokens` are registered in `auth.rs`; axum merges
    // the methods of the shared paths.
    Router::new()
        .route("/workspaces/{id}/invitations", get(list_invitations))
        .route(
            "/workspaces/{id}/invitations/{invitation}",
            delete(revoke_invitation),
        )
        .route(
            "/workspaces/{id}/invitations/{invitation}/link",
            post(new_invitation_link),
        )
        .route("/workspaces/{id}/tokens", get(list_tokens))
        .route("/workspaces/{id}/tokens/{token}", delete(revoke_token))
}

fn not_found(what: &str) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, format!("{what} not found"))
}

/// Workspace role of the caller (membership is required).
async fn role_in(st: &AppState, a: &Authed, ws: Uuid) -> ApiResult<Option<i64>> {
    let ctx = st.ctx_for(a, ws).await?;
    Ok(st.engine.principal(&ctx).await?.role)
}

/// The role `user` has in `ws` now; `None`: not a member.
pub(crate) async fn role_in_workspace(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
) -> ApiResult<Option<i64>> {
    let ctx = sync_server::AuthCtx {
        user_id: user,
        workspace_id: ws,
        scopes: sync_server::Scopes::FULL,
        system: false,
        token: None,
    };
    Ok(st.engine.principal(&ctx).await?.role)
}

pub(crate) async fn require_admin(
    st: &AppState,
    a: &Authed,
    ws: Uuid,
    write: bool,
) -> ApiResult<()> {
    let role = role_in(st, a, ws).await?;
    let scope = if write { Scope::Write } else { Scope::Read };
    authz::require_admin(role, a.scopes, scope)
}

/// `GET /workspaces/{id}/invitations`: invitations that can still be accepted, newest first.
async fn list_invitations(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, false).await?;
    let rows = store::open_invitations(&st.pg, ws).await?;
    Ok(Json(json!({
        "invitations": rows.iter().map(|r| json!({
            "id": r.id, "email": r.email, "role": r.role, "team_id": r.team_id,
            "created_at": r.created_at, "expires_at": r.expires_at, "invited_by": r.invited_by,
        })).collect::<Vec<_>>(),
    })))
}

/// `DELETE /workspaces/{id}/invitations/{invitation}`: the code can no longer be accepted.
async fn revoke_invitation(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, true).await?;
    if !store::delete_invitation(&st.pg, ws, id).await? {
        return Err(not_found("pending invitation"));
    }
    Ok(Json(json!({ "revoked": true })))
}

/// `POST /workspaces/{id}/invitations/{invitation}/link`: rotate the secret, restart the 7 days and
/// return the new code once. It only works for the invited email address.
async fn new_invitation_link(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, true).await?;
    a.signed_in()?;
    let token = new_token("inv");
    if !store::renew_invitation(&st.pg, ws, id, hash_token(&token)).await? {
        return Err(not_found("pending invitation"));
    }
    Ok(Json(json!({ "token": token, "link": invite_link(&token) })))
}

/// `GET /workspaces/{id}/tokens`: personal and agent tokens (never the secret or its hash).
async fn list_tokens(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    let admin = authz::is_admin(role_in(&st, &a, ws).await?);
    authz::require_scope(a.scopes, Scope::Read, "read scope required")?;
    let rows = store::tokens(&st.pg, ws, admin, a.account_id).await?;
    // An agent token also names its agent (its owner), as renamed since the key was made.
    Ok(Json(json!({
        "tokens": rows.iter().map(|r| {
            let agent = r.kind == "agent";
            json!({
                "id": r.id, "name": r.name, "kind": r.kind, "scopes": r.scopes,
                "account_id": r.account_id, "owner": r.owner,
                "agent_id": agent.then_some(r.account_id),
                "agent_name": agent.then_some(&r.owner),
                "created_at": r.created_at, "last_used_at": r.last_used_at,
            })
        }).collect::<Vec<_>>(),
    })))
}

/// `DELETE /workspaces/{id}/tokens/{token}`: delete the token and close its open connections on
/// every replica.
async fn revoke_token(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    let admin = authz::is_admin(role_in(&st, &a, ws).await?);
    authz::require_scope(a.scopes, Scope::Write, "write scope required")?;
    // A token someone else owns is reported as missing to non-admins.
    if !store::delete_token(&st.pg, ws, id, admin, a.account_id).await? {
        return Err(not_found("token"));
    }
    st.hub.publish_revoked(ws, id).await;
    Ok(Json(json!({ "revoked": true })))
}
