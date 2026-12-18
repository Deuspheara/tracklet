//! Accounts and sessions, the development login, creating personal/agent tokens and workspaces,
//! naming and renaming agents, sending and accepting invitations. Email sign-in lives in `signin.rs`; listing and revoking
//! tokens and invitations in `admin.rs`.
mod invitations;
mod store;

use crate::authz;
use crate::{error::*, i18n::Lang, state::*};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, patch, post},
};
use model::*;
use protocol::{Op, Transaction};
use serde::Deserialize;
use serde_json::{Value as Json_, json};
use sync_server::Scope;
use sync_server::{Scopes, Store, default_team_ops};
use sync_server::{testkit::system_ctx, transaction as mk_tx};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/dev-login", post(dev_login))
        .route("/me", get(me))
        .merge(account_routes())
}

/// Creating workspaces, invitations, agents and tokens.
pub(crate) fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces", post(create_workspace))
        .route("/workspaces/{id}/invitations", post(invite))
        .route("/invitations/accept", post(accept_invite))
        .route("/workspaces/{id}/agents", post(create_agent))
        .route("/workspaces/{id}/agents/{agent}", patch(rename_agent))
        .route("/workspaces/{id}/tokens", post(create_token))
}

#[derive(Deserialize)]
struct EmailBody {
    email: String,
}

/// `email` trimmed and lowercased, or `None` when it is not one address.
pub(crate) fn normalize_email(email: &str) -> Option<String> {
    let e = email.trim().to_lowercase();
    let one = e.len() <= 254
        && !e.contains(|c: char| c.is_whitespace() || c.is_control())
        && e.parse::<lettre::Address>().is_ok();
    one.then_some(e)
}

#[derive(Deserialize)]
struct TokenBody {
    token: String,
}

pub(crate) async fn account_for_email(st: &AppState, email: &str) -> ApiResult<(Uuid, String)> {
    let email = email.to_lowercase();
    if let Some(found) = store::account_by_email(&st.pg, &email).await? {
        return Ok(found);
    }
    let id = Uuid::now_v7();
    let name = email.split('@').next().unwrap_or("user").to_string();
    store::insert_account(&st.pg, id, &email, &name).await?;
    let (id, name) = store::account_by_email(&st.pg, &email)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    crate::billing::account_made(st, id, &email).await?;
    Ok((id, name))
}

pub(crate) async fn start_session(
    st: &AppState,
    account: Uuid,
    email: &str,
) -> ApiResult<Json<Json_>> {
    let session = create_session(st, account, None, Proof::Mail).await?;
    Ok(Json(
        json!({ "session_token": session, "account_id": account, "email": email }),
    ))
}

/// A new 90 day session of `account`: its bearer token.
/// The name of a session that is not a named device's: a browser's or the desktop app's. Such a
/// session ends 90 days after it began; a named device's is renewed while it is used.
pub(crate) const BROWSER_SESSION: &str = "session";
/// How the token of an installed app's session begins. The web API takes only these as a bearer
/// token: a browser's session stays in its cookie.
pub(crate) const APP_TOKEN: &str = "app";

/// What a person showed to open a session.
#[derive(Clone, Copy)]
pub(crate) enum Proof {
    /// A mailed code or link (or the development shortcut).
    Mail,
    /// The account's password: less than the others, it changes nothing about signing in.
    Password,
    /// This passkey.
    Passkey(Uuid),
    /// This restore key, which descends from `passkey` when it has one.
    Restore { key: Uuid, passkey: Option<Uuid> },
}

/// A new session of `account`, for the installed app on `device` or else a browser.
pub(crate) async fn create_session(
    st: &AppState,
    account: Uuid,
    device: Option<&str>,
    proof: Proof,
) -> ApiResult<String> {
    let session = new_token(if device.is_some() { APP_TOKEN } else { "sess" });
    let limit = crate::review::session_limit(st, account).await?;
    store::insert_session(
        &st.pg,
        hash_token(&session),
        account,
        device.unwrap_or(BROWSER_SESSION),
        limit,
        proof,
    )
    .await?;
    Ok(session)
}

/// Development shortcut (DEV_AUTH=1): sign in without email. Never enabled in production.
async fn dev_login(State(st): State<AppState>, Json(b): Json<EmailBody>) -> ApiResult<Json<Json_>> {
    if !st.cfg.dev_auth {
        return Err(ApiError::forbidden("dev login is disabled"));
    }
    let email = normalize_email(&b.email).ok_or_else(|| ApiError::bad("invalid email"))?;
    let (id, _) = account_for_email(&st, &email).await?;
    start_session(&st, id, &email).await
}

async fn me(State(st): State<AppState>, a: Authed) -> ApiResult<Json<Json_>> {
    let acc = store::account(&st.pg, a.account_id).await?;
    let ws = store::workspaces_of(&st.pg, a.account_id, a.workspace_lock).await?;
    Ok(Json(json!({
        "id": acc.id, "email": acc.email, "name": acc.name,
        "kind": acc.kind,
        "workspaces": ws.iter().map(|r| json!({"id": r.workspace_id, "slug": r.slug, "name": r.name})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct NewWorkspace {
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub team_name: Option<String>,
    #[serde(default)]
    pub team_key: Option<String>,
}

pub async fn user_entity_ops(
    st: &AppState,
    account: Uuid,
    role: i64,
    teams: &[Uuid],
) -> ApiResult<Vec<Op>> {
    let (email, name, kind) = store::profile(&st.pg, account).await?;
    let ms = Uuid::new_v5(&NS, format!("{account}/ws").as_bytes());
    let mut ops = vec![
        Op::Insert {
            model: ModelKind::User,
            id: account,
            fields: User {
                id: account,
                name,
                email,
                color: pick_color(account),
                kind: kind as i64,
                created_at: 0,
            }
            .to_fields(),
        },
        Op::Insert {
            model: ModelKind::Membership,
            id: ms,
            fields: Membership {
                id: ms,
                user_id: account,
                team_id: None,
                role,
            }
            .to_fields(),
        },
    ];
    for t in teams {
        let id = Uuid::new_v5(&NS, format!("{t}/member/{account}").as_bytes());
        ops.push(Op::Insert {
            model: ModelKind::Membership,
            id,
            fields: Membership {
                id,
                user_id: account,
                team_id: Some(*t),
                role: ROLE_MEMBER,
            }
            .to_fields(),
        });
    }
    Ok(ops)
}

pub fn pick_color(id: Uuid) -> String {
    const C: [&str; 8] = [
        "#5b6ee1", "#d1578a", "#2f9e8f", "#d98b2b", "#8a63d2", "#3b8ad9", "#c75a3c", "#6a9a3a",
    ];
    C[(id.as_u128() % 8) as usize].to_string()
}

pub(crate) async fn system_mutate(
    st: &AppState,
    ws: Uuid,
    actor: Uuid,
    ops: Vec<Op>,
) -> ApiResult<()> {
    let t: Transaction = mk_tx(ops);
    match st.engine.mutate(&system_ctx(ws, actor), t).await? {
        protocol::ServerMsg::Ack { .. } => Ok(()),
        protocol::ServerMsg::Nack { error, .. } => Err(ApiError::bad(error)),
        _ => Err(ApiError::internal("unexpected reply")),
    }
}

async fn create_workspace(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewWorkspace>,
) -> ApiResult<Json<Json_>> {
    a.unlimited()?;
    if b.name.trim().is_empty()
        || b.name.len() > 120
        || b.slug.len() < 2
        || b.slug.len() > 40
        || !b
            .slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(ApiError::bad("invalid name or slug"));
    }
    let key = b
        .team_key
        .clone()
        .unwrap_or_else(|| b.slug.chars().take(3).collect::<String>().to_uppercase());
    let team = b.team_name.as_deref().unwrap_or("General");
    let (ws, team) = add_workspace(&st, a.account_id, &b.name, &b.slug, team, &key).await?;
    Ok(Json(
        json!({ "id": ws, "slug": b.slug, "name": b.name, "team_id": team }),
    ))
}

/// Make a workspace of `owner`'s with one team: both ids.
pub(crate) async fn add_workspace(
    st: &AppState,
    owner: Uuid,
    name: &str,
    slug: &str,
    team_name: &str,
    team_key: &str,
) -> ApiResult<(Uuid, Uuid)> {
    let ws = Uuid::now_v7();
    let team = Uuid::now_v7();
    if !store::index_workspace(&st.pg, ws, slug, name).await? {
        return Err(ApiError(
            axum::http::StatusCode::CONFLICT,
            "slug already taken".into(),
        ));
    }
    store::add_member(&st.pg, ws, owner).await?;
    let mut ops = vec![Op::Insert {
        model: ModelKind::Workspace,
        id: ws,
        fields: Workspace {
            id: ws,
            name: name.into(),
            slug: slug.into(),
            created_at: 0,
        }
        .to_fields(),
    }];
    ops.extend(user_entity_ops(st, owner, ROLE_OWNER, &[]).await?);
    ops.extend(default_team_ops(team, team_name, team_key, 0, &[owner]));
    system_mutate(st, ws, owner, ops).await?;
    Ok((ws, team))
}

#[derive(Deserialize)]
struct InviteBody {
    email: String,
    #[serde(default = "default_role")]
    role: i64,
    team_id: Option<Uuid>,
}
fn default_role() -> i64 {
    ROLE_MEMBER
}

async fn invite(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    headers: HeaderMap,
    Json(b): Json<InviteBody>,
) -> ApiResult<Json<Json_>> {
    let ctx = st.ctx_for(&a, ws).await?;
    let p = st.engine.principal(&ctx).await?;
    authz::require_admin(p.role, a.scopes, Scope::Write)?;
    a.signed_in()?;
    let bad = || ApiError::bad("invalid email or role");
    let email = normalize_email(&b.email).ok_or_else(bad)?;
    if !authz::can_be_invited_as(b.role) {
        return Err(bad());
    }
    let who = invitations::Invitee {
        email,
        role: b.role,
        team_id: b.team_id,
    };
    let lang = Lang::from_headers(&headers);
    let token = invitations::send(&st, a.account_id, ws, who, lang).await?;
    Ok(Json(
        json!({ "invited": true, "token": if st.cfg.dev_auth { Some(token) } else { None } }),
    ))
}

async fn accept_invite(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<TokenBody>,
) -> ApiResult<Json<Json_>> {
    a.unlimited()?;
    let ws = invitations::accept(&st, a.account_id, &b.token).await?;
    Ok(Json(json!({ "workspace_id": ws })))
}

#[derive(Deserialize)]
struct AgentBody {
    name: String,
    #[serde(default)]
    team_ids: Vec<Uuid>,
    #[serde(default = "agent_scopes")]
    scopes: String,
}
fn agent_scopes() -> String {
    "read write comment".into()
}

/// Create an agent user (a workspace member with kind = agent) and a scoped token for it.
async fn create_agent(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(b): Json<AgentBody>,
) -> ApiResult<Json<Json_>> {
    let ctx = st.ctx_for(&a, ws).await?;
    let p = st.engine.principal(&ctx).await?;
    authz::require_admin(p.role, a.scopes, Scope::Write)?;
    a.signed_in()?;
    let name = agent_name(&b.name)?;
    let scopes = Scopes::parse(&b.scopes);
    // An agent never reaches further than the person who adds it: their teams, their scopes.
    if b.team_ids.iter().any(|t| !p.groups.contains(t)) {
        return Err(ApiError::forbidden(
            "you can only add an agent to teams you are in",
        ));
    }
    // Agents hold the content scopes only.
    let scope_text = scopes.and(Scopes::FULL).and(a.scopes).to_text();
    let (id, token) = add_agent(&st, ws, a.account_id, name, &b.team_ids, &scope_text).await?;
    Ok(Json(
        json!({ "agent_id": id, "name": name, "token": token }),
    ))
}

/// The name an agent is shown under (comments, history, the delegate picker): trimmed, 1 to 60
/// characters.
pub(crate) fn agent_name(raw: &str) -> ApiResult<&str> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::bad("an agent's name is 1 to 60 characters"));
    }
    Ok(name)
}

#[derive(Deserialize)]
struct RenameAgent {
    name: String,
}

/// `PATCH /workspaces/{id}/agents/{agent}`: rename an agent of the workspace, its account and its
/// `User` row, so its past and future work shows the new name. Admins only.
async fn rename_agent(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, agent)): Path<(Uuid, Uuid)>,
    Json(b): Json<RenameAgent>,
) -> ApiResult<Json<Json_>> {
    let ctx = st.ctx_for(&a, ws).await?;
    let p = st.engine.principal(&ctx).await?;
    authz::require_admin(p.role, a.scopes, Scope::Write)?;
    let name = agent_name(&b.name)?;
    // Only an agent that is a member here: a person, or another workspace's agent, is not found.
    if !store::rename_agent(&st.pg, ws, agent, name).await? {
        return Err(ApiError::not_found("no such agent in this workspace"));
    }
    if st.store.get(ws, ModelKind::User, agent).await?.is_some() {
        let fields = [("name".to_string(), Value::Str(name.into()))];
        let op = Op::Update {
            model: ModelKind::User,
            id: agent,
            fields: fields.into_iter().collect(),
        };
        system_mutate(&st, ws, a.account_id, vec![op]).await?;
    }
    Ok(Json(json!({ "agent_id": agent, "name": name })))
}

/// Make an agent account in `ws`, a member of `teams`, and its first token (`actor` is recorded as
/// who added it). `scopes` is the space separated list stored with the token.
pub(crate) async fn add_agent(
    st: &AppState,
    ws: Uuid,
    actor: Uuid,
    name: &str,
    teams: &[Uuid],
    scopes: &str,
) -> ApiResult<(Uuid, String)> {
    let id = Uuid::now_v7();
    let address = format!("agent+{id}@agents.local");
    store::insert_agent_account(&st.pg, id, address, name).await?;
    store::add_member(&st.pg, ws, id).await?;
    store::record_agent_creator(&st.pg, ws, id, actor).await?;
    let ops = user_entity_ops(st, id, ROLE_MEMBER, teams).await?;
    system_mutate(st, ws, actor, ops).await?;
    let token = issue_agent_token(st, ws, id, name, scopes).await?;
    Ok((id, token))
}

/// A new token of agent `agent` in `ws`; only its hash is stored.
pub(crate) async fn issue_agent_token(
    st: &AppState,
    ws: Uuid,
    agent: Uuid,
    name: &str,
    scopes: &str,
) -> ApiResult<String> {
    let token = new_token("agt");
    let stored = store::NewToken {
        hash: hash_token(&token),
        account: agent,
        workspace: ws,
        scopes,
        name,
    };
    store::insert_agent_token(&st.pg, stored).await?;
    Ok(token)
}

#[derive(Deserialize)]
struct PatBody {
    name: String,
    #[serde(default = "agent_scopes")]
    scopes: String,
}

async fn create_token(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(b): Json<PatBody>,
) -> ApiResult<Json<Json_>> {
    st.ctx_for(&a, ws).await?;
    a.unlimited()?;
    if a.kind != "session" {
        return Err(ApiError::forbidden(
            "only interactive sessions can mint tokens",
        ));
    }
    let token = new_token("pat");
    let stored = store::NewToken {
        hash: hash_token(&token),
        account: a.account_id,
        workspace: ws,
        scopes: &b.scopes,
        name: &b.name,
    };
    store::insert_personal_token(&st.pg, stored).await?;
    Ok(Json(json!({ "token": token })))
}
