//! What people are shown of agents' work: the lists of the overview and one run.
//!
//! Owns: hiding what the reader may not see. Not allowed: routes, or changing anything.
use super::store::{self, Reader};
use crate::ai::limits::Limit;
use crate::ai::privacy::{HIDDEN, Viewer};
use crate::ai::settings::{self, Settings};
use crate::ai::{budget, diff, recap, retention, signature};
use crate::api::view;
use crate::billing::cost_credits;
use crate::{error::*, state::*};
use serde_json::{Value as J, json};
use uuid::Uuid;

/// Rows of each list a page shows.
pub(super) const LISTED: i64 = 50;

/// An approval waiting, as its reader may see it.
pub(super) struct Shown {
    pub(super) approval: J,
    /// The issue it is about, when the reader may read it.
    pub(super) issue: Option<Uuid>,
    /// The tool's arguments, for a reader who may see all of what they are about.
    pub(super) input: Option<J>,
    /// Before and after of what it would change, for the same readers (TRK-444).
    pub(super) diff: Option<J>,
}

impl Shown {
    /// The approval with what it would change.
    pub(super) fn with_diff(mut self) -> J {
        if let Some(diff) = self.diff.take() {
            self.approval["diff"] = diff;
        }
        self.approval
    }

    /// With the arguments too, to change them before approving.
    pub(super) fn with_arguments(mut self) -> J {
        if let Some(input) = self.input.take() {
            self.approval["input"] = input;
        }
        self.with_diff()
    }
}

pub(super) async fn approvals(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    reader: Reader,
    viewer: &mut Viewer<'_>,
    limit: i64,
) -> ApiResult<Vec<Shown>> {
    let mut waiting = vec![];
    let mut seen = None;
    let now_ms = crate::clock::now_ms();
    for p in store::pending_approvals(&st.pg, reader, limit).await? {
        let own = p.requested_for == reader.account;
        let open = own || viewer.sees(Some(&p.preview)).await?;
        // Their own stays listed after they lose sight of an issue; its arguments do not.
        let editable = open && (!own || viewer.reads_issues(Some(&p.preview)).await?);
        let summary = if open {
            p.preview["summary"].clone()
        } else {
            json!(HIDDEN)
        };
        let targets = p.preview["targets"].as_array();
        let issue = targets
            .into_iter()
            .flatten()
            .find(|t| t["kind"] == "issue")
            .and_then(|t| t["id"].as_str()?.parse().ok())
            .filter(|_| open);
        let shown = json!({
            "id": p.id, "why": p.why, "tool": p.tool, "run_id": p.run_id,
            "summary": summary, "effect": p.preview["effect"],
            "rows": p.preview["rows"], "requested_for": p.requested_for,
            "requested_name": p.requested_name, "hidden": !open,
            "created_at": p.created, "expires_at": p.expires,
        });
        let mut diff = None;
        if editable && p.tool != "link_pr_to_issue" {
            if seen.is_none() {
                seen = Some(view(st, ctx).await?);
            }
            diff = seen
                .as_ref()
                .and_then(|v| diff::changes(v, &p.tool, &p.input, p.requested_for, now_ms))
                .and_then(|fields| serde_json::to_value(fields).ok());
        }
        waiting.push(Shown {
            diff,
            approval: shown,
            issue,
            input: editable.then_some(p.input),
        });
    }
    Ok(waiting)
}

pub(super) async fn calls(
    st: &AppState,
    reader: Reader,
    viewer: &mut Viewer<'_>,
) -> ApiResult<Vec<J>> {
    let mut calls = vec![];
    let latest = store::latest_calls(&st.pg, reader, LISTED).await?;
    let ids: Vec<Uuid> = latest.iter().map(|c| c.id).collect();
    let signed = signature::of_calls(&st.pg, reader.workspace, &ids).await?;
    for c in latest {
        let open = c.on_behalf_of == reader.account || viewer.sees(c.preview.as_ref()).await?;
        let preview = c.preview.unwrap_or_default();
        let (summary, problem) = if open {
            (preview["summary"].clone(), c.problem)
        } else {
            (json!(HIDDEN), None)
        };
        // The list is the reader's own calls, or an admin's: both are told the key's name.
        let signature = signed.get(&c.id).map(|s| s.told(true));
        calls.push(json!({
            "signature": signature,
            "id": c.id, "tool": c.tool, "status": c.status, "run_id": c.run_id,
            "summary": summary, "problem": problem, "hidden": !open,
            "on_behalf_of": c.on_behalf_of, "on_behalf_name": c.behalf_name,
            "can_undo": open && c.undoable && c.status == "done",
            "created_at": c.created,
        }));
    }
    Ok(calls)
}

pub(super) async fn runs(
    st: &AppState,
    reader: Reader,
    viewer: &mut Viewer<'_>,
) -> ApiResult<Vec<J>> {
    let mut listed = vec![];
    for r in store::latest_runs(&st.pg, reader, LISTED).await? {
        let open = r.created_by == reader.account || viewer.sees_run(r.id).await?;
        let (prompt, summary) = if open {
            (retention::or_gone(r.prompt), r.summary)
        } else {
            (HIDDEN.to_string(), None)
        };
        listed.push(json!({
            "id": r.id, "prompt": prompt, "status": r.status, "summary": summary,
            "problem": budget::shown_problem(r.problem), "created_by": r.created_by,
            "created_at": r.created, "stopped_by": r.stopped_by,
            "cost_micro_usd": r.cost_micro_usd,
            "cost_credits": cost_credits(r.cost_micro_usd), "hidden": !open,
        }));
    }
    Ok(listed)
}

/// The workspace's rules for agents, as the page shows them.
pub(super) fn rules(st: &AppState, settings: &Settings) -> J {
    json!({
        "enabled": settings.enabled,
        "confirm_writes": settings.confirm_writes,
        "pull_request_access": settings.pull_requests,
        "link_without_approval": settings.link_without_approval,
        "allowed_domains": settings.allowed_domains,
        "per_run": settings.limits.get(Limit::RunRows),
        "per_hour": settings.limits.get(Limit::HourRows),
        "batch": settings.limits.get(Limit::BatchRows),
        "limits": settings.listed(&st.cfg.ai_ceilings),
    })
}

/// What was said, without reasoning or raw results.
fn said(messages: &[store::Message], known: &[String]) -> Vec<J> {
    messages
        .iter()
        .flat_map(|m| {
            let blocks = m.content.as_array().cloned().unwrap_or_default();
            blocks.into_iter().filter_map(|b| {
                let text = match b["type"].as_str()? {
                    "text" => tools::inert(b["text"].as_str()?, known).into_owned(),
                    "tool_use" if b["name"] != recap::REPORT => {
                        format!("Used {}", b["name"].as_str()?)
                    }
                    _ => return None,
                };
                Some(json!({ "role": m.role, "text": text, "model": m.model }))
            })
        })
        .collect()
}

/// The run `id` as `a` may see it.
pub(super) async fn run(st: &AppState, a: &Authed, ws: Uuid, id: Uuid) -> ApiResult<J> {
    let r = store::run(&st.pg, id).await?;
    let messages = store::messages(&st.pg, id).await?;
    let open = r.created_by == a.account_id || {
        let ctx = st.ctx_for(a, ws).await?;
        Viewer::new(st, &ctx).await?.sees_run(id).await?
    };
    let (prompt, summary) = if open {
        (retention::or_gone(r.prompt), r.summary)
    } else {
        (HIDDEN.to_string(), None)
    };
    let used = budget::used(&st.pg, id).await?;
    let recap = match open {
        true => recap::of_runs(st, &[id]).await?.remove(&id),
        false => None,
    };
    let settings = settings::load(st, ws).await?;
    let limits = &settings.limits;
    let said = if open {
        said(&messages, &settings.known_hosts(st))
    } else {
        vec![]
    };
    Ok(json!({
        "id": id, "prompt": prompt, "status": r.status, "summary": summary,
        "recap": recap,
        "problem": budget::shown_problem(r.problem), "model": r.model, "turns": r.turns,
        "tokens": r.input_tokens + r.output_tokens, "said": said, "hidden": !open,
        "stopped_by": r.stopped_by, "cost_micro_usd": used.micro_usd,
        "cost_credits": cost_credits(used.micro_usd),
        // Without the time approvals waited.
        "working_ms": used.working_ms,
        // As they are now.
        "limits": {
            "run_turns": limits.get(Limit::RunTurns),
            "run_tokens": limits.get(Limit::RunTokens),
            "run_cost_cents": limits.get(Limit::RunCost),
            "run_cost_credits": limits.get(Limit::RunCost),
            "run_minutes": limits.get(Limit::RunMinutes),
        },
    }))
}
