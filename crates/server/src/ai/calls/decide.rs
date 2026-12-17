//! What people do with calls: approve or reject one, and undo one that was done.
//!
//! Owns: `Verdict`, `Decided`, `decide`, `undo`, `expire`. Tables: `ai_approvals`,
//! `ai_grants`.
//! Not allowed: approving what changed since it was shown, or for someone who may not do it.
use super::gate::{ask, count};
use super::{BATCH_MINUTES, CallError, CallState, advance, load, settle, waiting};
use crate::admin::role_in_workspace;
use crate::authz;
use crate::integrations::contract::agent;
use crate::integrations::outbox::enqueue;
use crate::state::AppState;
use serde::Serialize;
use serde_json::{Value as J, json};
use sqlx::PgConnection;
use tools::{ActingContext, Effect, Grant, Preview, ToolError, input_hash};
use uuid::Uuid;

/// What a person decided.
pub struct Verdict {
    pub approve: bool,
    /// Also allow up to this many more rows of the same tool in the run.
    pub batch: Option<u32>,
    /// Why not, which the agent is told; with a rejection only.
    pub reason: Option<String>,
    /// The input the person changed before approving; it must touch what was shown.
    pub input: Option<J>,
}

/// What came of deciding.
#[derive(Debug, Serialize)]
#[serde(tag = "decided", rename_all = "snake_case")]
pub enum Decided {
    /// Taken; `call` is where the call stands (a run's call is carried on by the run).
    Taken { call: Option<CallState> },
    /// What it would touch changed since it was shown: `approval` shows it as it is now.
    Changed { approval: Uuid },
}

async fn notify_run(tx: &mut PgConnection, run: Uuid) -> sqlx::Result<()> {
    let input = agent::Input { run };
    enqueue(tx, agent::WORKFLOW, &agent::id(run), agent::DECIDED, &input).await
}

/// `by` (signed in as themselves) decides approval `id` of workspace `ws`: the person it was
/// asked for, or an admin, and only someone who may do the action.
pub async fn decide(
    st: &AppState,
    ws: Uuid,
    id: Uuid,
    by: Uuid,
    verdict: Verdict,
) -> Result<Decided, CallError> {
    let found = sqlx::query!(
        r#"SELECT call_id, requested_for, preview, expires_at > now() AS "live!"
           FROM ai_approvals WHERE id = $1 AND workspace_id = $2 AND status = 'pending'"#,
        id,
        ws
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or(CallError::Missing("approval waiting"))?;
    let role = role_in_workspace(st, ws, by)
        .await
        .map_err(|e| CallError::Retry(e.1))?;
    if !authz::can_decide_for(by, role, found.requested_for) {
        return Err(CallError::Forbidden(
            "only the person who asked, or an admin, decides".into(),
        ));
    }
    let call = load(st, found.call_id).await?;
    if !found.live {
        waiting(st, call.id).await?;
        return Err(CallError::Conflict("the approval has expired".into()));
    }
    let shown: Preview = serde_json::from_value(found.preview)
        .map_err(|_| CallError::Conflict("the approval cannot be read".into()))?;
    let registry = crate::ai::registry(st);
    let tool = registry.get(&call.tool).ok_or(CallError::Missing("tool"))?;
    // Rejecting needs no right to act; approving does, for the one approving and for the one
    // acted for.
    let input = verdict.input.as_ref().unwrap_or(&call.input);
    let now = if verdict.approve {
        let decider = ActingContext {
            on_behalf_of: by,
            grant: Grant {
                read: true,
                write: true,
            },
            ..call.context()
        };
        preview_for(tool.as_ref(), &decider, input).await?;
        match looked_at(tool.as_ref(), &call, &shown, verdict.input.as_ref()).await {
            Ok(looked) => Some(looked),
            Err(CallError::Retry(p)) => return Err(CallError::Retry(p)),
            // A bad edit leaves the approval waiting.
            Err(e) if verdict.input.is_some() => return Err(e),
            Err(e) => {
                sqlx::query!(
                    "UPDATE ai_approvals SET status = 'void', decided_at = now() WHERE id = $1",
                    id
                )
                .execute(&st.pg)
                .await?;
                settle(st, call.id, "failed", Some(&e.to_string())).await?;
                if let Some(run) = call.run {
                    let mut tx = st.pg.begin().await?;
                    notify_run(&mut tx, run).await?;
                    tx.commit().await?;
                }
                return Err(e);
            }
        }
    } else {
        None
    };
    let mut tx = st.pg.begin().await?;
    // Used once: whoever changes the row from pending decides.
    let status = match &now {
        None => "rejected",
        Some((_, true)) => "void",
        Some(_) => "approved",
    };
    let taken = sqlx::query!(
        "UPDATE ai_approvals SET status = $2, decided_by = $3, decided_at = now()
         WHERE id = $1 AND status = 'pending' AND expires_at > now()",
        id,
        status,
        by
    )
    .execute(&mut *tx)
    .await?;
    if taken.rows_affected() == 0 {
        return Err(CallError::Conflict("it was decided already".into()));
    }
    let Some((now, _)) = now else {
        sqlx::query!(
            "UPDATE ai_tool_calls SET status = 'rejected', problem = $2, finished_at = now()
             WHERE id = $1 AND status = 'waiting'",
            call.id,
            verdict.reason
        )
        .execute(&mut *tx)
        .await?;
        if let Some(run) = call.run {
            notify_run(&mut tx, run).await?;
        }
        tx.commit().await?;
        return Ok(Decided::Taken {
            call: Some(CallState::Rejected {
                reason: verdict.reason,
            }),
        });
    };
    if status == "void" {
        let why = "changed";
        let again = ask(&mut tx, &call, &now, why).await?;
        tx.commit().await?;
        return Ok(Decided::Changed { approval: again });
    }
    if let Some(rows) = verdict.batch {
        let Some(run) = call.run else {
            return Err(CallError::Conflict("a batch belongs to a run".into()));
        };
        if now.effect != Effect::Write || crate::ai::boards::is(&call.tool) {
            return Err(CallError::Conflict(
                "what leaves Tracklet, removes things or changes dashboards is approved one call \
                 at a time"
                    .into(),
            ));
        }
        let settings = crate::ai::settings::load(st, ws).await?;
        let cap = settings.policy().limits.batch;
        sqlx::query!(
            "INSERT INTO ai_grants (approval_id, workspace_id, run_id, tool, rows_left, expires_at)
             VALUES ($1, $2, $3, $4, $5, now() + make_interval(mins => $6))",
            id,
            ws,
            run,
            call.tool,
            i32::try_from(rows.min(cap)).unwrap_or(0),
            BATCH_MINUTES
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE ai_approvals SET batch_rows = $2 WHERE id = $1",
            id,
            i32::try_from(rows.min(cap)).unwrap_or(0)
        )
        .execute(&mut *tx)
        .await?;
    }
    if let Some(edited) = &verdict.input {
        if *edited != call.input {
            sqlx::query!("UPDATE ai_approvals SET edited = true WHERE id = $1", id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query!(
            "UPDATE ai_tool_calls SET input = $2, input_hash = $3
             WHERE id = $1 AND status = 'waiting'",
            call.id,
            edited,
            input_hash(&call.tool, edited)
        )
        .execute(&mut *tx)
        .await?;
    }
    // Approved rows count too.
    count(&mut tx, &call, now.rows).await?;
    sqlx::query!(
        "UPDATE ai_tool_calls SET status = 'allowed', preview = $2
         WHERE id = $1 AND status = 'waiting'",
        call.id,
        json!(now)
    )
    .execute(&mut *tx)
    .await?;
    if let Some(run) = call.run {
        notify_run(&mut tx, run).await?;
    }
    tx.commit().await?;
    let state = match call.run {
        Some(_) => None,
        // Over MCP nothing else will carry it on.
        None => Some(advance(st, call.id).await?),
    };
    Ok(Decided::Taken { call: state })
}

/// The call as it is now, and whether that differs from what was `shown`. With an edit, what was
/// shown is compared first, without it: the edit of a call that changed meanwhile is dropped.
async fn looked_at(
    tool: &dyn tools::Tool,
    call: &super::Call,
    shown: &Preview,
    edit: Option<&J>,
) -> Result<(Preview, bool), CallError> {
    let now = preview_for(tool, &call.context(), &call.input).await;
    let differs = |now: &Preview| now.targets != shown.targets || now.effect != shown.effect;
    let Some(edit) = edit else {
        return now.map(|now| {
            let changed = differs(&now);
            (now, changed)
        });
    };
    match now {
        Ok(now) if differs(&now) => return Ok((now, true)),
        Err(CallError::Retry(p)) => return Err(CallError::Retry(p)),
        // It cannot be done as shown; the edit may be what makes it right.
        _ => {}
    }
    let edited = preview_for(tool, &call.context(), edit).await?;
    // An edit may change what is written, not what it is written to.
    let to = |p: &Preview| -> Vec<(String, String)> {
        let targets = p.targets.iter();
        targets.map(|t| (t.kind.clone(), t.id.clone())).collect()
    };
    if to(&edited) != to(shown) || edited.effect != shown.effect || edited.rows != shown.rows {
        return Err(CallError::Conflict(
            "the edited change touches something else than what was shown".into(),
        ));
    }
    Ok((edited, false))
}

async fn preview_for(
    tool: &dyn tools::Tool,
    ctx: &ActingContext,
    input: &J,
) -> Result<Preview, CallError> {
    tool.preview(ctx, input).await.map_err(|e| match e {
        ToolError::Forbidden(p) => CallError::Forbidden(p),
        ToolError::Invalid(p) | ToolError::TargetChanged(p) => CallError::Conflict(p),
        ToolError::Unavailable(p) => CallError::Retry(p),
    })
}

/// Take back a call that was done, as `by`: the person it acted for, or an admin.
pub async fn undo(st: &AppState, ws: Uuid, id: Uuid, by: Uuid) -> Result<(), CallError> {
    let call = load(st, id).await?;
    if call.workspace != ws {
        return Err(CallError::Missing("call"));
    }
    let role = role_in_workspace(st, ws, by)
        .await
        .map_err(|e| CallError::Retry(e.1))?;
    if !authz::can_decide_for(by, role, call.on_behalf_of) {
        return Err(CallError::Forbidden(
            "only the person it acted for, or an admin, undoes it".into(),
        ));
    }
    if call.status != "done" {
        return Err(CallError::Conflict(
            "only what was done can be undone".into(),
        ));
    }
    let undo = sqlx::query_scalar!("SELECT undo FROM ai_tool_calls WHERE id = $1", id)
        .fetch_one(&st.pg)
        .await?
        .ok_or_else(|| CallError::Conflict("there is nothing to undo".into()))?;
    let registry = crate::ai::registry(st);
    let tool = registry.get(&call.tool).ok_or(CallError::Missing("tool"))?;
    let ctx = ActingContext {
        on_behalf_of: by,
        grant: Grant {
            read: true,
            write: true,
        },
        ..call.context()
    };
    tool.undo(&ctx, &undo).await.map_err(|e| match e {
        ToolError::Forbidden(p) => CallError::Forbidden(p),
        ToolError::Invalid(p) => CallError::Conflict(p),
        ToolError::TargetChanged(p) => CallError::Conflict(format!("not undone: {p}")),
        ToolError::Unavailable(p) => CallError::Retry(p),
    })?;
    sqlx::query!(
        "UPDATE ai_tool_calls SET status = 'undone', undone_at = now(), undone_by = $2
         WHERE id = $1 AND status = 'done'",
        id,
        by
    )
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// Close what nobody decided in time.
pub async fn expire(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query!(
        "WITH late AS (
             UPDATE ai_approvals SET status = 'expired'
             WHERE status = 'pending' AND expires_at <= now() RETURNING call_id)
         UPDATE ai_tool_calls SET status = 'expired', finished_at = now(),
                problem = 'nobody decided in time'
         WHERE id IN (SELECT call_id FROM late) AND status = 'waiting'"
    )
    .execute(pg)
    .await?;
    Ok(())
}
