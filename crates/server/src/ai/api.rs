//! The AI layer's endpoints. People (signed in as themselves) see what agents asked and did,
//! decide approvals, undo, start runs and set the workspace's rules. Agents with an API key call
//! tools; they can neither approve nor change the rules.
//!
//! Owns: `GET /workspaces/{id}/ai`, `PUT .../ai/settings`, `POST .../ai/approvals/{approval}`,
//! `POST .../ai/calls/{call}/undo`, `POST .../ai/runs`, `GET .../ai/chats`, `GET .../ai/chats/{chat}`, `GET .../ai/runs/{run}`,
//! `POST .../ai/runs/{run}/cancel`, `POST /api/v1/ai/tools/{tool}`, `GET /api/v1/ai/calls/{id}`.
//! Not allowed: deciding anything the pipeline decides.
use super::budget;
use super::calls::{self, CallError, Decided, NewCall, Verdict};
use super::limits::Limit;
use super::privacy::{HIDDEN, Viewer};
use super::runs;
use super::settings::{self, Change, SaveError};
use crate::admin::{require_admin, role_in_workspace};
use crate::api_doc::ErrorBody;
use crate::integrations::contract::agent;
use crate::integrations::outbox::enqueue;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post, put},
};
use model::{ROLE_ADMIN, ROLE_MEMBER};
use serde::Deserialize;
use serde_json::{Value as J, json};
use tools::Grant;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Rows of each list a page shows.
const LISTED: i64 = 50;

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

impl From<CallError> for ApiError {
    fn from(e: CallError) -> Self {
        let status = match &e {
            CallError::Retry(_) => StatusCode::SERVICE_UNAVAILABLE,
            CallError::Missing(_) => StatusCode::NOT_FOUND,
            CallError::Forbidden(_) => StatusCode::FORBIDDEN,
            CallError::Conflict(_) => StatusCode::CONFLICT,
        };
        ApiError(status, e.to_string())
    }
}

/// A member of `ws` signed in as themselves; answers their role.
pub(super) async fn person(st: &AppState, a: &Authed, ws: Uuid) -> ApiResult<i64> {
    if a.is_api_token() {
        return Err(ApiError::forbidden("sign in to look after agents"));
    }
    st.ctx_for(a, ws).await?;
    role_in_workspace(st, ws, a.account_id)
        .await?
        .filter(|role| *role >= ROLE_MEMBER)
        .ok_or_else(|| ApiError::forbidden("members only"))
}

/// What waits, what was done and what ran: a member's own, an admin's everyone's.
async fn overview(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    let admin = person(&st, &a, ws).await? >= ROLE_ADMIN;
    let mut viewer = Viewer::new(&st, &st.ctx_for(&a, ws).await?).await?;
    calls::expire(&st.pg).await?;
    let settings = settings::load(&st, ws).await?;
    let approvals = sqlx::query!(
        r#"SELECT p.id, p.why, p.preview, c.tool, c.run_id, p.requested_for,
                  b.name AS "requested_name?",
                  (extract(epoch FROM p.created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM p.expires_at) * 1000)::bigint AS "expires!"
           FROM ai_approvals p
           JOIN ai_tool_calls c ON c.id = p.call_id
           LEFT JOIN accounts b ON b.id = p.requested_for
           WHERE p.workspace_id = $1 AND p.status = 'pending' AND ($2 OR p.requested_for = $3)
           ORDER BY p.created_at LIMIT $4"#,
        ws,
        admin,
        a.account_id,
        LISTED
    )
    .fetch_all(&st.pg)
    .await?;
    let done = sqlx::query!(
        r#"SELECT c.id, c.tool, c.status, c.preview, c.problem, c.run_id, c.on_behalf_of,
                  c.undo IS NOT NULL AS "undoable!", b.name AS "behalf_name?",
                  (extract(epoch FROM c.created_at) * 1000)::bigint AS "created!"
           FROM ai_tool_calls c LEFT JOIN accounts b ON b.id = c.on_behalf_of
           WHERE c.workspace_id = $1 AND ($2 OR c.on_behalf_of = $3)
             -- Reading is logged but not listed.
             AND coalesce(c.preview->>'effect', '') <> 'read'
           ORDER BY c.created_at DESC LIMIT $4"#,
        ws,
        admin,
        a.account_id,
        LISTED
    )
    .fetch_all(&st.pg)
    .await?;
    let started = sqlx::query!(
        r#"SELECT id, prompt, status, summary, problem, created_by, stopped_by, cost_micro_usd,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!"
           FROM ai_runs WHERE workspace_id = $1 AND ($2 OR created_by = $3)
           ORDER BY created_at DESC LIMIT $4"#,
        ws,
        admin,
        a.account_id,
        LISTED
    )
    .fetch_all(&st.pg)
    .await?;
    let mut waiting = vec![];
    for p in approvals {
        let open = p.requested_for == a.account_id || viewer.sees(Some(&p.preview)).await?;
        let summary = if open {
            p.preview["summary"].clone()
        } else {
            json!(HIDDEN)
        };
        waiting.push(json!({
            "id": p.id, "why": p.why, "tool": p.tool, "run_id": p.run_id,
            "summary": summary, "effect": p.preview["effect"],
            "rows": p.preview["rows"], "requested_for": p.requested_for,
            "requested_name": p.requested_name, "hidden": !open,
            "created_at": p.created, "expires_at": p.expires,
        }));
    }
    let mut calls = vec![];
    for c in done {
        let open = c.on_behalf_of == a.account_id || viewer.sees(c.preview.as_ref()).await?;
        let preview = c.preview.unwrap_or_default();
        let (summary, problem) = if open {
            (preview["summary"].clone(), c.problem)
        } else {
            (json!(HIDDEN), None)
        };
        calls.push(json!({
            "id": c.id, "tool": c.tool, "status": c.status, "run_id": c.run_id,
            "summary": summary, "problem": problem, "hidden": !open,
            "on_behalf_of": c.on_behalf_of, "on_behalf_name": c.behalf_name,
            "can_undo": open && c.undoable && c.status == "done",
            "created_at": c.created,
        }));
    }
    let mut runs_listed = vec![];
    for r in started {
        let open = r.created_by == a.account_id || viewer.sees_run(r.id).await?;
        let (prompt, summary) = if open {
            (r.prompt, r.summary)
        } else {
            (HIDDEN.to_string(), None)
        };
        runs_listed.push(json!({
            "id": r.id, "prompt": prompt, "status": r.status, "summary": summary,
            "problem": r.problem, "created_by": r.created_by, "created_at": r.created,
            "stopped_by": r.stopped_by, "cost_micro_usd": r.cost_micro_usd, "hidden": !open,
        }));
    }
    Ok(Json(json!({
        "settings": {
            "enabled": settings.enabled,
            "confirm_writes": settings.confirm_writes,
            "pull_request_access": settings.pull_requests,
            "link_without_approval": settings.link_without_approval,
            "per_run": settings.limits.get(Limit::RunRows),
            "per_hour": settings.limits.get(Limit::HourRows),
            "batch": settings.limits.get(Limit::BatchRows),
            "limits": settings.listed(&st.cfg.ai_ceilings),
        },
        "runs_unavailable": runs::unavailable_to(&st, a.account_id).await?,
        "model": st.cfg.model.as_ref().map(|m| m.model.clone()),
        "approvals": waiting,
        "calls": calls,
        "runs": runs_listed,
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
    settings::save(&st, ws, a.account_id, &change)
        .await
        .map_err(|e| match e {
            SaveError::Invalid(why) => ApiError::bad(why),
            SaveError::Database(e) => ApiError::from(e),
        })?;
    Ok(Json(json!({ "saved": true })))
}

#[derive(Deserialize)]
struct Decision {
    approve: bool,
    #[serde(default)]
    batch: Option<u32>,
}

async fn decide(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, approval)): Path<(Uuid, Uuid)>,
    Json(body): Json<Decision>,
) -> ApiResult<Json<Decided>> {
    person(&st, &a, ws).await?;
    if !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("this sign-in cannot write"));
    }
    let verdict = Verdict {
        approve: body.approve,
        batch: body.batch.filter(|_| body.approve),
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
    if !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("this sign-in cannot write"));
    }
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
    if !a.scopes.has(sync_server::Scope::Write) {
        return Err(ApiError::forbidden("this sign-in cannot write"));
    }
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
    let admin = person(st, a, ws).await? >= ROLE_ADMIN;
    sqlx::query_scalar!(
        "SELECT id FROM ai_runs WHERE id = $1 AND workspace_id = $2
             AND ($3 OR created_by = $4)",
        id,
        ws,
        admin,
        a.account_id
    )
    .fetch_optional(&st.pg)
    .await?
    .map(|_| ())
    .ok_or_else(|| ApiError::not_found("no such run"))
}

async fn run(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    visible(&st, &a, ws, id).await?;
    let r = sqlx::query!(
        r#"SELECT prompt, status, summary, problem, model, turns, input_tokens, output_tokens,
                  created_by, stopped_by
           FROM ai_runs WHERE id = $1"#,
        id
    )
    .fetch_one(&st.pg)
    .await?;
    let messages = sqlx::query!(
        "SELECT role, content, model FROM ai_messages WHERE run_id = $1 ORDER BY seq",
        id
    )
    .fetch_all(&st.pg)
    .await?;
    let open = r.created_by == a.account_id || {
        let ctx = st.ctx_for(&a, ws).await?;
        Viewer::new(&st, &ctx).await?.sees_run(id).await?
    };
    let (prompt, summary) = if open {
        (r.prompt, r.summary)
    } else {
        (HIDDEN.to_string(), None)
    };
    let used = budget::used(&st.pg, id).await?;
    let limits = settings::load(&st, ws).await?.limits;
    // What was said, without reasoning or raw results.
    let said: Vec<J> = messages
        .iter()
        .filter(|_| open)
        .flat_map(|m| {
            let blocks = m.content.as_array().cloned().unwrap_or_default();
            blocks.into_iter().filter_map(|b| {
                let text = match b["type"].as_str()? {
                    "text" => b["text"].as_str()?.to_string(),
                    "tool_use" => format!("Used {}", b["name"].as_str()?),
                    _ => return None,
                };
                Some(json!({ "role": m.role, "text": text, "model": m.model }))
            })
        })
        .collect();
    Ok(Json(json!({
        "id": id, "prompt": prompt, "status": r.status, "summary": summary,
        "problem": r.problem, "model": r.model, "turns": r.turns,
        "tokens": r.input_tokens + r.output_tokens, "said": said, "hidden": !open,
        "stopped_by": r.stopped_by, "cost_micro_usd": used.micro_usd,
        // Without the time approvals waited.
        "working_ms": used.working_ms,
        // As they are now.
        "limits": {
            "run_turns": limits.get(Limit::RunTurns),
            "run_tokens": limits.get(Limit::RunTokens),
            "run_cost_cents": limits.get(Limit::RunCost),
            "run_minutes": limits.get(Limit::RunMinutes),
        },
    })))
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
        let slug = sqlx::query_scalar!(
            "SELECT slug FROM workspaces_index WHERE workspace_id = $1",
            ws
        )
        .fetch_optional(&st.pg)
        .await?
        .unwrap_or_default();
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
    // An AI assistant signed in by OAuth makes every change here, through the gate.
    let assistant = a
        .oauth_grant()
        .is_some_and(|g| g.kind == crate::state::GrantKind::Assistant);
    if !super::KEYED.contains(&tool.as_str()) && !assistant {
        return Err(ApiError::not_found("no such tool"));
    }
    let id = Uuid::now_v7();
    let call = NewCall {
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
        input: body.input,
        model_ref: None,
    };
    let state = calls::start(&st, call).await?;
    answer(&st, ws, id, state).await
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
    sqlx::query_scalar!(
        "SELECT id FROM ai_tool_calls
         WHERE id = $1 AND workspace_id = $2 AND on_behalf_of = $3 AND run_id IS NULL",
        id,
        ws,
        a.account_id
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| ApiError::not_found("no such call"))?;
    let state = calls::advance(&st, id).await?;
    answer(&st, ws, id, state).await
}
