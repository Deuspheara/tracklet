//! A conversation with the agent as the app shows it: what was asked, the model's reasoning in
//! summary, its words, each tool call with its answer or the approval it waits for, and what is
//! being written now. Shown to the person whose chat it is, and to nobody else: it repeats what
//! only they may be able to read.
//!
//! Owns: `list`, `one`.
//! Not allowed: writing, beyond closing approvals whose time passed.
mod store;

use super::api::person;
use super::budget;
use super::calls;
use super::limits::Limit;
use super::recap::{self, REPORT};
use super::retention;
use super::runs::{self, call_id};
use super::settings;
use crate::billing::cost_credits;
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
    let chats = store::chats(&st.pg, ws, a.account_id, LISTED).await?;
    let settings = settings::load(&st, ws).await?;
    let chats: Vec<J> = chats
        .into_iter()
        .map(|c| json!({ "id": c.id, "title": retention::or_gone(c.title), "status": c.status, "used_at": c.used }))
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
    let found = store::turns(&st.pg, ws, a.account_id, chat).await?;
    if found.is_empty() {
        return Err(ApiError::not_found("no such chat"));
    }
    let ids: Vec<Uuid> = found.iter().map(|r| r.id).collect();
    let mut calls: HashMap<Uuid, J> = store::calls(&st.pg, &ids)
        .await?
        .into_iter()
        .map(|c| (c.id, shown_call(c, a.account_id)))
        .collect();
    let replies = store::replies(&st.pg, &ids).await?;
    // The chat is its owner's own, so each run's recap is theirs to read.
    let mut recaps = recap::of_runs(&st, &ids).await?;
    let settings = settings::load(&st, ws).await?;
    let known = settings.known_hosts(&st);
    let turns: Vec<J> = found
        .into_iter()
        .map(|r| {
            let recap = recaps.remove(&r.id);
            let mut shown = turn(r, &replies, &mut calls, &known);
            shown["recap"] = json!(recap);
            shown
        })
        .collect();
    let batch = settings.limits.get(Limit::BatchRows);
    Ok(Json(json!({ "id": chat, "turns": turns, "batch": batch })))
}

/// A tool call of `account`'s chat as shown, with its pending approval.
fn shown_call(c: store::Call, account: Uuid) -> J {
    let preview = c.preview.unwrap_or_default();
    let approval = c.approval.map(|id| {
        json!({
            "id": id, "why": c.why, "tool": c.tool, "run_id": c.run_id,
            "summary": preview["summary"],
            "effect": preview["effect"], "rows": preview["rows"],
            "requested_for": account, "requested_name": J::Null, "hidden": false,
            "created_at": c.asked, "expires_at": c.expires,
        })
    });
    json!({
        "call": c.id, "status": c.status, "summary": preview["summary"],
        "effect": preview["effect"], "problem": c.problem, "result": c.result,
        "can_undo": c.undoable && c.status == "done", "approval": approval,
    })
}

/// A block of the model's words, as a chat may show it.
fn words(kind: &str, text: &J, known: &[String]) -> J {
    let text = text.as_str().map(|t| tools::inert(t, known));
    json!({ "type": kind, "text": text })
}

/// What is being written now.
fn live_blocks(live: Option<&J>, known: &[String]) -> Vec<J> {
    live.and_then(J::as_array)
        .into_iter()
        .flatten()
        .filter_map(|b| match b["type"].as_str()? {
            "thinking" => Some(words("thinking", &b["thinking"], known)),
            "text" => Some(words("text", &b["text"], known)),
            // What `report` is told shows in the recap, not as a card.
            "tool_use" if b["name"] != REPORT => {
                Some(json!({ "type": "calling", "name": b["name"] }))
            }
            _ => None,
        })
        .collect()
}

/// One run of the chat: what was asked and what came back.
fn turn(
    r: store::Turn,
    replies: &[store::Reply],
    calls: &mut HashMap<Uuid, J>,
    known: &[String],
) -> J {
    let blocks: Vec<J> = replies
        .iter()
        .filter(|m| m.run_id == r.id)
        .filter_map(|m| m.content.as_array())
        .flatten()
        .filter_map(|b| shown(b, r.id, calls, known))
        .collect();
    let live = live_blocks(r.live.as_ref(), known);
    json!({
        "id": r.id, "prompt": retention::or_gone(r.prompt), "status": r.status,
        "problem": budget::shown_problem(r.problem),
        "stopped_by": r.stopped_by, "created_at": r.created,
        "cost_micro_usd": r.cost_micro_usd,
        "cost_credits": cost_credits(r.cost_micro_usd), "blocks": blocks, "live": live,
    })
}

/// A block of a reply, as shown; a tool call with where it stands.
fn shown(block: &J, run: Uuid, calls: &mut HashMap<Uuid, J>, known: &[String]) -> Option<J> {
    match block["type"].as_str()? {
        "thinking" => {
            block["thinking"].as_str().filter(|t| !t.is_empty())?;
            Some(words("thinking", &block["thinking"], known))
        }
        "text" => Some(words("text", &block["text"], known)),
        "tool_use" if block["name"] != REPORT => {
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
