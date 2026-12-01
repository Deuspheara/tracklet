//! A conversation with the agent as the app shows it: what was asked, the model's reasoning in
//! summary, its words, each tool call with its answer or the approval it waits for, and what is
//! being written now. Shown to the person whose chat it is, and to nobody else: it repeats what
//! only they may be able to read.
//!
//! Owns: `list`, `one`.
//! Not allowed: writing, beyond closing approvals whose time passed.
use super::api::person;
use super::calls;
use super::limits::Limit;
use super::runs::{self, call_id};
use super::settings;
use crate::{error::*, state::*};
use axum::{
    Json,
    extract::{Path, State},
};
use serde_json::{Value as J, json};
use std::collections::HashMap;
use uuid::Uuid;

/// Chats listed.
const LISTED: i64 = 60;

/// The person's chats, the one last used first.
pub(super) async fn list(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
) -> ApiResult<Json<J>> {
    person(&st, &a, ws).await?;
    let chats = sqlx::query!(
        r#"SELECT coalesce(chat, id) AS "id!",
                  (array_agg(prompt ORDER BY created_at, id))[1] AS "title!",
                  (array_agg(status ORDER BY created_at DESC, id DESC))[1] AS "status!",
                  (extract(epoch FROM max(created_at)) * 1000)::bigint AS "used!"
           FROM ai_runs WHERE workspace_id = $1 AND created_by = $2
           GROUP BY coalesce(chat, id) ORDER BY max(created_at) DESC LIMIT $3"#,
        ws,
        a.account_id,
        LISTED
    )
    .fetch_all(&st.pg)
    .await?;
    let settings = settings::load(&st, ws).await?;
    let chats: Vec<J> = chats
        .into_iter()
        .map(|c| json!({ "id": c.id, "title": c.title, "status": c.status, "used_at": c.used }))
        .collect();
    Ok(Json(json!({
        "chats": chats,
        "unavailable": runs::unavailable_to(&st, a.account_id)
            .await?
            .or_else(|| (!settings.enabled).then(|| tools::Refusal::Off.words())),
        "limits": settings.listed(&st.cfg.ai_ceilings),
    })))
}

/// One chat, oldest first.
pub(super) async fn one(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, chat)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    person(&st, &a, ws).await?;
    calls::expire(&st.pg).await?;
    let found = sqlx::query!(
        r#"SELECT id, prompt, status, problem, stopped_by, live, cost_micro_usd,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!"
           FROM ai_runs
           WHERE coalesce(chat, id) = $1 AND workspace_id = $2 AND created_by = $3
           ORDER BY created_at, id"#,
        chat,
        ws,
        a.account_id
    )
    .fetch_all(&st.pg)
    .await?;
    if found.is_empty() {
        return Err(ApiError::not_found("no such chat"));
    }
    let ids: Vec<Uuid> = found.iter().map(|r| r.id).collect();
    let mut calls = HashMap::new();
    for c in sqlx::query!(
        r#"SELECT c.id, c.status, c.preview, c.problem, c.result, c.run_id, c.tool,
                  c.undo IS NOT NULL AS "undoable!",
                  p.id AS "approval?", p.why AS "why?",
                  (extract(epoch FROM p.created_at) * 1000)::bigint AS "asked?",
                  (extract(epoch FROM p.expires_at) * 1000)::bigint AS "expires?"
           FROM ai_tool_calls c
           LEFT JOIN ai_approvals p ON p.call_id = c.id AND p.status = 'pending'
           WHERE c.run_id = ANY($1)"#,
        &ids
    )
    .fetch_all(&st.pg)
    .await?
    {
        let preview = c.preview.unwrap_or_default();
        let approval = c.approval.map(|id| {
            json!({
                "id": id, "why": c.why, "tool": c.tool, "run_id": c.run_id,
                "summary": preview["summary"],
                "effect": preview["effect"], "rows": preview["rows"],
                "requested_for": a.account_id, "requested_name": J::Null, "hidden": false,
                "created_at": c.asked, "expires_at": c.expires,
            })
        });
        calls.insert(
            c.id,
            json!({
                "call": c.id, "status": c.status, "summary": preview["summary"],
                "effect": preview["effect"], "problem": c.problem, "result": c.result,
                "can_undo": c.undoable && c.status == "done", "approval": approval,
            }),
        );
    }
    let messages = sqlx::query!(
        "SELECT run_id, content FROM ai_messages
         WHERE run_id = ANY($1) AND role = 'assistant' ORDER BY run_id, seq",
        &ids
    )
    .fetch_all(&st.pg)
    .await?;
    let turns: Vec<J> = found
        .into_iter()
        .map(|r| {
            let blocks: Vec<J> = messages
                .iter()
                .filter(|m| m.run_id == r.id)
                .filter_map(|m| m.content.as_array())
                .flatten()
                .filter_map(|b| shown(b, r.id, &mut calls))
                .collect();
            let live: Vec<J> = r
                .live
                .as_ref()
                .and_then(J::as_array)
                .into_iter()
                .flatten()
                .filter_map(|b| match b["type"].as_str()? {
                    "thinking" => Some(json!({ "type": "thinking", "text": b["thinking"] })),
                    "text" => Some(json!({ "type": "text", "text": b["text"] })),
                    "tool_use" => Some(json!({ "type": "calling", "name": b["name"] })),
                    _ => None,
                })
                .collect();
            json!({
                "id": r.id, "prompt": r.prompt, "status": r.status, "problem": r.problem,
                "stopped_by": r.stopped_by, "created_at": r.created,
                "cost_micro_usd": r.cost_micro_usd, "blocks": blocks, "live": live,
            })
        })
        .collect();
    let batch = settings::load(&st, ws).await?.limits.get(Limit::BatchRows);
    Ok(Json(json!({ "id": chat, "turns": turns, "batch": batch })))
}

/// A block of a reply, as shown; a tool call with where it stands.
fn shown(block: &J, run: Uuid, calls: &mut HashMap<Uuid, J>) -> Option<J> {
    match block["type"].as_str()? {
        "thinking" => {
            let text = block["thinking"].as_str().filter(|t| !t.is_empty())?;
            Some(json!({ "type": "thinking", "text": text }))
        }
        "text" => Some(json!({ "type": "text", "text": block["text"] })),
        "tool_use" => {
            let mut call = calls
                .remove(&call_id(run, block["id"].as_str()?))
                .unwrap_or_else(|| json!({ "status": "proposed" }));
            call["type"] = json!("tool");
            call["name"] = block["name"].clone();
            call["input"] = block["input"].clone();
            Some(call)
        }
        _ => None,
    }
}
