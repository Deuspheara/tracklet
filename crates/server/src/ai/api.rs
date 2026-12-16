//! The AI layer's endpoints. People (signed in as themselves) see what agents asked and did,
//! decide approvals, undo, start runs and set the workspace's rules. Agents with an API key call
//! tools; they can neither approve nor change the rules.
//!
//! Owns: `GET /workspaces/{id}/ai`, `PUT .../ai/settings`, `POST .../ai/approvals/{approval}`,
//! `POST .../ai/calls/{call}/undo`, `POST .../ai/runs`, `GET .../ai/chats`, `GET .../ai/chats/{chat}`, `GET .../ai/runs/{run}`,
//! `POST .../ai/runs/{run}/cancel`, `POST /api/v1/ai/tools/{tool}`, `GET /api/v1/ai/calls/{id}`.
//! Not allowed: deciding anything the pipeline decides.
mod shown;
mod store;

/// The most approvals the queue of things to check lists.
const QUEUED: i64 = 200;

use super::calls::{self, Decided, NewCall, Verdict};
use super::privacy::Viewer;
use super::runs;
use super::settings::{self, Change};
use crate::admin::{require_admin, role_in_workspace};
use crate::api_doc::ErrorBody;
use crate::authz;
use crate::integrations::contract::agent;
use crate::integrations::outbox::enqueue;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value as J, json};
use store::Reader;
use sync_server::Scope;
use tools::Grant;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/workspaces/{id}/ai", get(overview))
        .route("/workspaces/{id}/ai/settings", put(set_settings))
        .route("/workspaces/{id}/ai/approvals/{approval}", post(decide))
        .route("/workspaces/{id}/ai/calls/{call}/undo", post(undo))
        .route("/workspaces/{id}/ai/runs", post(start_run))
        .route("/workspaces/{id}/ai/chats", get(super::chats::list))
        .route("/workspaces/{id}/ai/chats/{chat}", get(super::chats::one))
        .route("/workspaces/{id}/ai/runs/{run}", get(run))
        .route("/workspaces/{id}/ai/runs/{run}/cancel", post(cancel_run))
}

pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ai/tools/{tool}", post(call_tool))
        .route("/api/v1/ai/calls/{id}", get(call_state))
}

/// A member of `ws` signed in as themselves; answers their role.
pub(super) async fn person(st: &AppState, a: &Authed, ws: Uuid) -> ApiResult<i64> {
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to look after agents"));
    }
    st.ctx_for(a, ws).await?;
    role_in_workspace(st, ws, a.account_id)
        .await?
        .filter(|role| authz::is_full_member(*role))
        .ok_or_else(|| ApiError::forbidden("members only"))
}

/// The approvals waiting that `account`, signed in as themselves, may look at in `ws`: what was
/// asked for them, or all of them for an admin. Oldest first, each with the issue it is about
/// when the account may read it, and with the arguments of those it may see in full.
pub(crate) async fn waiting_for(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    admin: bool,
) -> ApiResult<Vec<(J, Option<Uuid>)>> {
    let mut viewer = Viewer::new(st, ctx).await?;
    let reader = Reader {
        workspace: ctx.workspace_id,
        account: ctx.user_id,
        admin,
    };
    let waiting = shown::approvals(st, ctx, reader, &mut viewer, QUEUED).await?;
    Ok(waiting
        .into_iter()
        .map(|a| {
            let issue = a.issue;
            (a.with_arguments(), issue)
        })
        .collect())
}

/// What waits, what was done and what ran: a member's own, an admin's everyone's.
async fn overview(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    let admin = authz::is_admin(person(&st, &a, ws).await?);
    let ctx = st.ctx_for(&a, ws).await?;
    let mut viewer = Viewer::new(&st, &ctx).await?;
    calls::expire(&st.pg).await?;
    let settings = settings::load(&st, ws).await?;
    let reader = Reader {
        workspace: ws,
        account: a.account_id,
        admin,
    };
    let approvals = shown::approvals(&st, &ctx, reader, &mut viewer, shown::LISTED).await?;
    // The arguments are read on `/review`; here only what they would change.
    let approvals: Vec<J> = approvals.into_iter().map(shown::Shown::with_diff).collect();
    let calls = shown::calls(&st, reader, &mut viewer).await?;
    let started = shown::runs(&st, reader, &mut viewer).await?;
    Ok(Json(json!({
        "settings": shown::rules(&st, &settings),
        "runs_unavailable": runs::unavailable_to(&st, a.account_id).await?,
        "model": st.cfg.model.as_ref().map(|m| m.model.clone()),
        "approvals": approvals,
        "calls": calls,
        "runs": started,
    })))
}

async fn set_settings(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(change): Json<Change>,
) -> ApiResult<Json<J>> {
    person(&st, &a, ws).await?;
    require_admin(&st, &a, ws, true).await?;
    settings::save(&st, ws, a.account_id, &change).await?;
    Ok(Json(json!({ "saved": true })))
}

#[derive(Deserialize)]
struct Decision {
    approve: bool,
    #[serde(default)]
    batch: Option<u32>,
    /// Why not; the agent is told. With a rejection only.
    #[serde(default)]
    reason: Option<String>,
    /// The tool's arguments as the person changed them. With an approval only.
    #[serde(default)]
    input: Option<J>,
}

/// Longest reason of a rejection, in characters.
const REASON_MAX: usize = 1000;

async fn decide(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, approval)): Path<(Uuid, Uuid)>,
    Json(body): Json<Decision>,
) -> ApiResult<Json<Decided>> {
    person(&st, &a, ws).await?;
    authz::require_scope(a.scopes, Scope::Write, "this sign-in cannot write")?;
    let reason = body.reason.as_deref().map(str::trim);
    let reason = reason.filter(|r| !r.is_empty() && !body.approve);
    if reason.is_some_and(|r| r.chars().count() > REASON_MAX) {
        return Err(ApiError::bad("say why in 1,000 characters or less"));
    }
    let verdict = Verdict {
        approve: body.approve,
        batch: body.batch.filter(|_| body.approve),
        reason: reason.map(str::to_string),
        input: body.input.filter(|_| body.approve),
    };
    let decided = calls::decide(&st, ws, approval, a.account_id, verdict).await?;
    Ok(Json(decided))
}

async fn undo(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, call)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    person(&st, &a, ws).await?;
    authz::require_scope(a.scopes, Scope::Write, "this sign-in cannot write")?;
    calls::undo(&st, ws, call, a.account_id).await?;
    Ok(Json(json!({ "undone": true })))
}

#[derive(Deserialize)]
struct Ask {
    prompt: String,
    /// The chat this goes on with; a new one without.
    #[serde(default)]
    chat: Option<Uuid>,
}

async fn start_run(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(body): Json<Ask>,
) -> ApiResult<Json<J>> {
    person(&st, &a, ws).await?;
    authz::require_scope(a.scopes, Scope::Write, "this sign-in cannot write")?;
    let prompt = body.prompt.trim();
    if prompt.is_empty() || prompt.len() > runs::MAX_PROMPT {
        return Err(ApiError::bad(
            "say what the agent should do, in less than 8,000 characters",
        ));
    }
    if !settings::load(&st, ws).await?.enabled {
        return Err(ApiError::forbidden(tools::Refusal::Off.words()));
    }
    let id = runs::create(&st, ws, a.account_id, prompt, body.chat).await?;
    Ok(Json(json!({ "id": id, "chat": body.chat.unwrap_or(id) })))
}

/// The run `id` of `ws`, if `a` may see it.
async fn visible(st: &AppState, a: &Authed, ws: Uuid, id: Uuid) -> ApiResult<()> {
    let admin = authz::is_admin(person(st, a, ws).await?);
    let reader = Reader {
        workspace: ws,
        account: a.account_id,
        admin,
    };
    if !store::has_run(&st.pg, reader, id).await? {
        return Err(ApiError::not_found("no such run"));
    }
    Ok(())
}

async fn run(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    visible(&st, &a, ws, id).await?;
    Ok(Json(shown::run(&st, &a, ws, id).await?))
}

async fn cancel_run(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    visible(&st, &a, ws, id).await?;
    runs::cancel(&st, id).await.map_err(ApiError::internal)?;
    let mut tx = st.pg.begin().await?;
    let input = agent::Input { run: id };
    enqueue(
        &mut tx,
        agent::WORKFLOW,
        &agent::id(id),
        agent::CANCEL,
        &input,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "cancelled": true })))
}

#[derive(Deserialize, ToSchema)]
struct ToolCall {
    #[serde(default)]
    workspace: Option<Uuid>,
    /// The tool's arguments.
    #[schema(value_type = Object)]
    input: J,
}

/// Where the person decides.
fn approval_page(st: &AppState, slug: &str) -> String {
    format!("{}/app/{slug}/settings/agents", st.cfg.public_url)
}

async fn answer(
    st: &AppState,
    ws: Uuid,
    call: Uuid,
    state: calls::CallState,
) -> ApiResult<Json<J>> {
    let waiting = matches!(state, calls::CallState::Waiting { .. });
    let mut body = serde_json::to_value(state).map_err(ApiError::internal)?;
    body["call"] = json!(call);
    if waiting {
        let slug = store::slug(&st.pg, ws).await?.unwrap_or_default();
        body["approve_at"] = json!(approval_page(st, &slug));
    }
    Ok(Json(body))
}

/// A tool called with an API key: it acts as the key's account, within the key's scopes.
#[utoipa::path(
    post, path = "/api/v1/ai/tools/{tool}", operation_id = "callTool", tag = "agents",
    params(("tool" = String, Path, description = "The tool's name.")),
    request_body = ToolCall,
    responses((status = 200, description = "Where the call stands, with its `call` id; `approve_at` when it waits for a person.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such tool for this token.", body = ErrorBody),
        (status = 409, description = "The call cannot go on in its state.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema.", body = ErrorBody),
        (status = 503, description = "Worth another try; nothing was done.", body = ErrorBody))
)]
async fn call_tool(
    State(st): State<AppState>,
    a: Authed,
    Path(tool): Path<String>,
    Json(body): Json<ToolCall>,
) -> ApiResult<Json<J>> {
    let ws = body
        .workspace
        .or(a.workspace_lock)
        .ok_or_else(|| ApiError::bad("`workspace` is required"))?;
    st.ctx_for(&a, ws).await?;
    may_call(&a, &tool)?;
    let id = Uuid::now_v7();
    let call = keyed_call(&a, ws, id, tool, body.input);
    let state = calls::start(&st, call).await?;
    answer(&st, ws, id, state).await
}

/// An AI assistant signed in by OAuth makes every change here, through the gate; a key only the
/// tools made for keys.
fn may_call(a: &Authed, tool: &str) -> ApiResult<()> {
    let assistant = a
        .oauth_grant()
        .is_some_and(|g| g.kind == crate::state::GrantKind::Assistant);
    if !crate::ai::KEYED.contains(&tool) && !assistant {
        return Err(ApiError::not_found("no such tool"));
    }
    Ok(())
}

/// The call of `tool` by `a`'s key, within the key's scopes.
fn keyed_call(a: &Authed, ws: Uuid, id: Uuid, tool: String, input: J) -> NewCall {
    NewCall {
        id,
        workspace: ws,
        on_behalf_of: a.account_id,
        grant: Grant {
            read: a.scopes.has(sync_server::Scope::Read),
            write: a.scopes.has(sync_server::Scope::Write),
        },
        run: None,
        token: Some(a.token_id),
        app_grant: a.oauth_grant().map(|g| g.id),
        tool,
        input,
        model_ref: None,
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Of {
    #[serde(default)]
    workspace: Option<Uuid>,
}

/// Where a call of this key's account stands, after an approval for instance.
#[utoipa::path(
    get, path = "/api/v1/ai/calls/{id}", operation_id = "getToolCall", tag = "agents",
    params(("id" = Uuid, Path, description = "The call id."), Of),
    responses((status = 200, description = "Where the call stands, with its `call` id; `approve_at` when it waits for a person.", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such call of this account.", body = ErrorBody),
        (status = 409, description = "The call cannot go on in its state.", body = ErrorBody),
        (status = 503, description = "Worth another try; nothing was done.", body = ErrorBody))
)]
async fn call_state(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<Uuid>,
    Query(q): Query<Of>,
) -> ApiResult<Json<J>> {
    let ws = q
        .workspace
        .or(a.workspace_lock)
        .ok_or_else(|| ApiError::bad("`workspace` is required"))?;
    st.ctx_for(&a, ws).await?;
    if !store::has_keyed_call(&st.pg, ws, a.account_id, id).await? {
        return Err(ApiError::not_found("no such call"));
    }
    let state = calls::advance(&st, id).await?;
    answer(&st, ws, id, state).await
}
