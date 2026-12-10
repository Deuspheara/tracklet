//! Accounts and sessions, the development login, creating personal/agent tokens and workspaces,
//! naming and renaming agents, sending and accepting invitations. Email sign-in lives in `signin.rs`; listing and revoking
//! tokens and invitations in `admin.rs`.
use crate::{error::*, i18n::Lang, mail, state::*, throttle};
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
    if let Some(r) = sqlx::query!("SELECT id, name FROM accounts WHERE email = $1", email)
        .fetch_optional(&st.pg)
        .await?
    {
        return Ok((r.id, r.name));
    }
    let id = Uuid::now_v7();
    let name = email.split('@').next().unwrap_or("user").to_string();
    sqlx::query!(
        "INSERT INTO accounts (id, email, name) VALUES ($1,$2,$3) ON CONFLICT (email) DO NOTHING",
        id,
        email,
        name
    )
    .execute(&st.pg)
    .await?;
    let r = sqlx::query!("SELECT id, name FROM accounts WHERE email = $1", email)
        .fetch_one(&st.pg)
        .await?;
    crate::billing::account_made(st, r.id, &email).await?;
    Ok((r.id, r.name))
}

pub(crate) async fn start_session(
    st: &AppState,
    account: Uuid,
    email: &str,
) -> ApiResult<Json<Json_>> {
    let session = create_session(st, account, None).await?;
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

/// A new session of `account`, for the installed app on `device` or else a browser.
pub(crate) async fn create_session(
    st: &AppState,
    account: Uuid,
    device: Option<&str>,
) -> ApiResult<String> {
    let session = new_token(if device.is_some() { APP_TOKEN } else { "sess" });
    let limit = crate::review::session_limit(st, account).await?;
    sqlx::query!(
        "INSERT INTO api_tokens (token_hash, account_id, kind, scopes, name, expires_at, workspace_id) VALUES ($1,$2,'session','read write comment',$3, now() + interval '90 days', $4)",
        hash_token(&session),
        account,
        device.unwrap_or(BROWSER_SESSION),
        limit
    )
    .execute(&st.pg)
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
    let acc = sqlx::query!(
        "SELECT id, email, name, kind FROM accounts WHERE id = $1",
        a.account_id
    )
    .fetch_one(&st.pg)
    .await?;
    let ws = sqlx::query!(
        r#"SELECT w.workspace_id AS "workspace_id!", w.slug AS "slug!", w.name AS "name!" FROM workspaces_index w JOIN workspace_members m ON m.workspace_id = w.workspace_id WHERE m.account_id = $1 AND w.deleting_at IS NULL AND ($2::uuid IS NULL OR w.workspace_id = $2) ORDER BY w.name"#,
        a.account_id,
        a.workspace_lock
    )
    .fetch_all(&st.pg)
    .await?;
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
    let acc = sqlx::query!(
        "SELECT email, name, kind FROM accounts WHERE id = $1",
        account
    )
    .fetch_one(&st.pg)
    .await?;
    let (email, name, kind): (String, String, i16) = (acc.email, acc.name, acc.kind);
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
    let r = sqlx::query!(
        "INSERT INTO workspaces_index (workspace_id, slug, name) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        ws,
        slug,
        name
    )
    .execute(&st.pg)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiError(
            axum::http::StatusCode::CONFLICT,
            "slug already taken".into(),
        ));
    }
    sqlx::query!(
        "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2)",
        ws,
        owner
    )
    .execute(&st.pg)
    .await?;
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

/// Invitation mails in an hour: to one address, and from one account. Each is a mail sent in
/// our name to someone who may not have asked for it (TRK-285).
const INVITES_PER_ADDRESS: u32 = 5;
const INVITES_PER_ACCOUNT: u32 = 100;

async fn invite(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    headers: HeaderMap,
    Json(b): Json<InviteBody>,
) -> ApiResult<Json<Json_>> {
    let ctx = st.ctx_for(&a, ws).await?;
    let p = st.engine.principal(&ctx).await?;
    if p.role.unwrap_or(0) < ROLE_ADMIN || !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("admins only"));
    }
    let bad = || ApiError::bad("invalid email or role");
    let email = normalize_email(&b.email).ok_or_else(bad)?;
    if !(ROLE_GUEST..=ROLE_ADMIN).contains(&b.role) {
        return Err(bad());
    }
    let bucket = format!("invite:account:{}", a.account_id);
    throttle::allow_per(&st, &bucket, INVITES_PER_ACCOUNT, 3600).await?;
    let bucket = throttle::email_bucket("invite", &email);
    throttle::allow_per(&st, &bucket, INVITES_PER_ADDRESS, 3600).await?;
    let token = new_token("inv");
    // One pending invitation per address: a new one replaces the old, so revoking it revokes all.
    let mut tx = st.pg.begin().await?;
    sqlx::query!(
        "DELETE FROM invitations WHERE workspace_id = $1 AND email = $2 AND accepted_at IS NULL",
        ws,
        email
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO invitations (token_hash, workspace_id, email, role, team_id, invited_by, expires_at) VALUES ($1,$2,$3,$4,$5,$6, now() + interval '7 days')",
        hash_token(&token),
        ws,
        email,
        b.role as i16,
        b.team_id,
        a.account_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let (inviter, workspace): (String, String) = sqlx::query_as(
        "SELECT a.name, w.name FROM accounts a, workspaces_index w
         WHERE a.id = $1 AND w.workspace_id = $2",
    )
    .bind(a.account_id)
    .bind(ws)
    .fetch_one(&st.pg)
    .await?;
    let lang = Lang::from_headers(&headers);
    let message = mail::invitation_message(
        &st.cfg.public_url,
        &email,
        &token,
        &inviter,
        &workspace,
        lang,
    );
    if let Err(e) = st.mailer.send(&email, message).await {
        tracing::error!(error = %e, "invitation mail could not be sent");
        // A development server hands the code back instead.
        if !st.cfg.dev_auth {
            return Err(ApiError(
                axum::http::StatusCode::BAD_GATEWAY,
                "the invitation was created, but the email could not be sent: copy its link in \
                 Settings, Members"
                    .into(),
            ));
        }
    }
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
    let hash = hash_token(&b.token);
    let gone = || ApiError::bad("invalid or expired invitation");
    let pending = sqlx::query!(
        "SELECT email FROM invitations WHERE token_hash = $1 AND accepted_at IS NULL AND expires_at > now()",
        hash
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(gone)?;
    let acc = sqlx::query!("SELECT email FROM accounts WHERE id = $1", a.account_id)
        .fetch_one(&st.pg)
        .await?;
    // Checked before consuming: a wrong account must not burn someone else's invitation.
    if acc.email != pending.email {
        return Err(ApiError::forbidden(
            "this invitation was sent to a different email",
        ));
    }
    // Atomic claim: loses cleanly against a concurrent revoke or second accept.
    let r = sqlx::query!(
        "UPDATE invitations SET accepted_at = now() WHERE token_hash = $1 AND accepted_at IS NULL AND expires_at > now() RETURNING workspace_id, role, team_id",
        hash
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(gone)?;
    let (ws, role, team): (Uuid, i16, Option<Uuid>) = (r.workspace_id, r.role, r.team_id);
    sqlx::query!(
        "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        ws,
        a.account_id
    )
    .execute(&st.pg)
    .await?;
    // The invited team may have been deleted since.
    let mut teams: Vec<Uuid> = team.into_iter().collect();
    if let Some(t) = team
        && st.store.get(ws, ModelKind::Team, t).await?.is_none()
    {
        teams.clear();
    }
    // Someone already in the workspace (or removed from it) keeps their rows and role: the
    // invitation only adds what is missing.
    let mut ops = vec![];
    for op in user_entity_ops(&st, a.account_id, role as i64, &teams).await? {
        let Op::Insert { model, id, .. } = &op else {
            continue;
        };
        if st.store.get(ws, *model, *id).await?.is_none() {
            ops.push(op);
        }
    }
    if !ops.is_empty() {
        system_mutate(&st, ws, a.account_id, ops).await?;
    }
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
    if p.role.unwrap_or(0) < ROLE_ADMIN || !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("admins only"));
    }
    let name = agent_name(&b.name)?;
    let scopes = Scopes::parse(&b.scopes);
    // Agents hold the content scopes only.
    let scope_text = scopes.and(Scopes::FULL).to_text();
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
    if p.role.unwrap_or(0) < ROLE_ADMIN || !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("admins only"));
    }
    let name = agent_name(&b.name)?;
    // Only an agent that is a member here: a person, or another workspace's agent, is not found.
    let renamed = sqlx::query_scalar!(
        "UPDATE accounts SET name = $3 WHERE id = $2 AND kind = 1
           AND EXISTS (SELECT 1 FROM workspace_members m WHERE m.workspace_id = $1 AND m.account_id = $2)
         RETURNING id",
        ws,
        agent,
        name
    )
    .fetch_optional(&st.pg)
    .await?;
    if renamed.is_none() {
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
    sqlx::query!(
        "INSERT INTO accounts (id, email, name, kind) VALUES ($1,$2,$3,1)",
        id,
        format!("agent+{id}@agents.local"),
        name
    )
    .execute(&st.pg)
    .await?;
    sqlx::query!(
        "INSERT INTO workspace_members (workspace_id, account_id) VALUES ($1,$2)",
        ws,
        id
    )
    .execute(&st.pg)
    .await?;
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
    sqlx::query!(
        "INSERT INTO api_tokens (token_hash, account_id, workspace_id, kind, scopes, name) VALUES ($1,$2,$3,'agent',$4,$5)",
        hash_token(&token),
        agent,
        ws,
        scopes,
        name
    )
    .execute(&st.pg)
    .await?;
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
    sqlx::query!(
        "INSERT INTO api_tokens (token_hash, account_id, workspace_id, kind, scopes, name) VALUES ($1,$2,$3,'personal',$4,$5)",
        hash_token(&token),
        a.account_id,
        ws,
        b.scopes,
        b.name
    )
    .execute(&st.pg)
    .await?;
    Ok(Json(json!({ "token": token })))
}
