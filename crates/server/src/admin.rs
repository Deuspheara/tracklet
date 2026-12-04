//! Settings administration: list and revoke pending invitations and API / agent tokens.
//!
//! Invitations are admin/owner only. Tokens: admins and owners see and revoke every personal and
//! agent token of the workspace, other members only their own personal tokens. Secrets are never
//! returned by a list (only their hashes are stored); "copy invite link" issues a *new* secret and
//! invalidates the previous one.
use crate::{error::*, mail::invite_link, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
};
use model::*;
use serde_json::{Value as J, json};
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
async fn role_in(st: &AppState, a: &Authed, ws: Uuid) -> ApiResult<i64> {
    let ctx = st.ctx_for(a, ws).await?;
    Ok(st.engine.principal(&ctx).await?.role.unwrap_or(0))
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
    let scoped = if write {
        a.scopes.has(sync_server::Scope::Write)
    } else {
        a.scopes.has(sync_server::Scope::Read)
    };
    if role < ROLE_ADMIN || !scoped {
        return Err(ApiError::forbidden("admins only"));
    }
    Ok(())
}

/// `GET /workspaces/{id}/invitations`: invitations that can still be accepted, newest first.
async fn list_invitations(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    require_admin(&st, &a, ws, false).await?;
    let rows = sqlx::query!(
        r#"SELECT i.id, i.email, i.role, i.team_id,
                  (extract(epoch FROM i.created_at) * 1000)::bigint AS "created_at!",
                  (extract(epoch FROM i.expires_at) * 1000)::bigint AS "expires_at!",
                  b.name AS "invited_by?"
           FROM invitations i LEFT JOIN accounts b ON b.id = i.invited_by
           WHERE i.workspace_id = $1 AND i.accepted_at IS NULL AND i.expires_at > now()
           ORDER BY i.created_at DESC, i.email"#,
        ws
    )
    .fetch_all(&st.pg)
    .await?;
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
    let r = sqlx::query!(
        "DELETE FROM invitations WHERE id = $1 AND workspace_id = $2 AND accepted_at IS NULL",
        id,
        ws
    )
    .execute(&st.pg)
    .await?;
    if r.rows_affected() == 0 {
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
    let token = new_token("inv");
    let r = sqlx::query!(
        "UPDATE invitations SET token_hash = $1, expires_at = now() + interval '7 days' WHERE id = $2 AND workspace_id = $3 AND accepted_at IS NULL",
        hash_token(&token),
        id,
        ws
    )
    .execute(&st.pg)
    .await?;
    if r.rows_affected() == 0 {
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
    let admin = role_in(&st, &a, ws).await? >= ROLE_ADMIN;
    if !a.scopes.has(sync_server::Scope::Read) {
        return Err(ApiError::forbidden("read scope required"));
    }
    let rows = sqlx::query!(
        r#"SELECT t.id, t.name, t.kind, t.scopes, t.account_id, o.name AS "owner!",
                  (extract(epoch FROM t.created_at) * 1000)::bigint AS "created_at!",
                  (extract(epoch FROM t.last_used_at) * 1000)::bigint AS "last_used_at?"
           FROM api_tokens t JOIN accounts o ON o.id = t.account_id
           WHERE t.workspace_id = $1 AND t.kind IN ('personal', 'agent')
             AND (t.expires_at IS NULL OR t.expires_at > now())
             AND ($2 OR (t.kind = 'personal' AND t.account_id = $3))
           ORDER BY t.created_at DESC, t.name"#,
        ws,
        admin,
        a.account_id
    )
    .fetch_all(&st.pg)
    .await?;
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
    let admin = role_in(&st, &a, ws).await? >= ROLE_ADMIN;
    if !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("write scope required"));
    }
    // A token someone else owns is reported as missing to non-admins.
    let r = sqlx::query!(
        "DELETE FROM api_tokens WHERE id = $1 AND workspace_id = $2 AND kind IN ('personal', 'agent') AND ($3 OR (kind = 'personal' AND account_id = $4))",
        id,
        ws,
        admin,
        a.account_id
    )
    .execute(&st.pg)
    .await?;
    if r.rows_affected() == 0 {
        return Err(not_found("token"));
    }
    st.hub.publish_revoked(ws, id).await;
    Ok(Json(json!({ "revoked": true })))
}
