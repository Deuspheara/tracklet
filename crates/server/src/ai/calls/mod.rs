//! The one way a tool is called, whoever calls: preview (which checks the person's rights),
//! the gate (which counts rows under a lock), an approval when one is needed, execution, and
//! undo. Every step is kept, and running any of them again acts once.
//!
//! Owns: `NewCall`, `CallState`, `start`, `advance`, and what `decide` exports. Tables:
//! `ai_tool_calls`, `ai_approvals`, `ai_writes`.
//! Parts: `gate` (may it happen), `decide` (what people do with calls).
//! Not allowed: a call that runs without the gate or an approval.
mod decide;
mod gate;

pub use decide::{Decided, Verdict, decide, expire, undo};

use crate::state::AppState;
use gate::gate;
use serde::Serialize;
use serde_json::Value as J;
use sqlx::PgConnection;
use tools::{ActingContext, Grant, Preview, ToolError, input_hash};
use uuid::Uuid;

/// How long a person has to decide.
const APPROVAL_DAYS: i32 = 7;
/// How long a batch lasts.
const BATCH_MINUTES: i32 = 60;
/// Times a call is previewed again because what it touches changed under it.
const AGAIN: usize = 3;

/// A call as it arrives.
pub struct NewCall {
    /// Names the call: the same id again is the same call.
    pub id: Uuid,
    pub workspace: Uuid,
    pub on_behalf_of: Uuid,
    pub grant: Grant,
    pub run: Option<Uuid>,
    pub token: Option<Uuid>,
    /// The connected app (OAuth grant) the call is made by.
    pub app_grant: Option<Uuid>,
    pub tool: String,
    pub input: J,
    pub model_ref: Option<String>,
}

/// Where a call stands.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum CallState {
    Done {
        result: J,
    },
    /// A person must decide before `expires_at` (ms since the epoch).
    Waiting {
        approval: Uuid,
        summary: String,
        expires_at: i64,
    },
    /// The gate or the person's rights said no.
    Refused {
        problem: String,
    },
    Rejected {
        /// What the person said, if anything.
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    Expired,
    Failed {
        problem: String,
    },
    Undone,
}

/// What a run is told of a call a person rejected.
pub(super) fn declined(reason: Option<String>) -> String {
    match reason {
        Some(why) => format!("The person declined this action: {why}"),
        None => "The person declined this action.".into(),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CallError {
    /// Worth another try; nothing was lost.
    #[error("{0}")]
    Retry(String),
    #[error("no such {0}")]
    Missing(&'static str),
    #[error("{0}")]
    Forbidden(String),
    /// It is not in a state where that can be done.
    #[error("{0}")]
    Conflict(String),
}

impl From<sqlx::Error> for CallError {
    fn from(e: sqlx::Error) -> Self {
        tracing::warn!(error = %e, "database error in a tool call");
        CallError::Retry("the database could not be asked".into())
    }
}

struct Call {
    id: Uuid,
    workspace: Uuid,
    on_behalf_of: Uuid,
    grant: Grant,
    run: Option<Uuid>,
    token: Option<Uuid>,
    /// The connected app (OAuth grant) the call is made by.
    app_grant: Option<Uuid>,
    tool: String,
    input: J,
    preview: Option<Preview>,
    status: String,
    result: Option<J>,
    problem: Option<String>,
}

impl Call {
    fn context(&self) -> ActingContext {
        ActingContext {
            workspace: self.workspace,
            on_behalf_of: self.on_behalf_of,
            grant: self.grant,
            run: self.run,
            call: self.id,
        }
    }
}

async fn load(st: &AppState, id: Uuid) -> Result<Call, CallError> {
    let r = sqlx::query!(
        "SELECT workspace_id, on_behalf_of, may_read, may_write, run_id, token_id, grant_id,
                tool, input, preview, status, result, problem
         FROM ai_tool_calls WHERE id = $1",
        id
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or(CallError::Missing("call"))?;
    Ok(Call {
        id,
        workspace: r.workspace_id,
        on_behalf_of: r.on_behalf_of,
        grant: Grant {
            read: r.may_read,
            write: r.may_write,
        },
        run: r.run_id,
        token: r.token_id,
        app_grant: r.grant_id,
        tool: r.tool,
        input: r.input,
        preview: r.preview.and_then(|p| serde_json::from_value(p).ok()),
        status: r.status,
        result: r.result,
        problem: r.problem,
    })
}

/// Keep a call as proposed, unless it is kept already.
pub async fn record(tx: &mut PgConnection, call: &NewCall) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO ai_tool_calls
             (id, workspace_id, run_id, token_id, on_behalf_of, may_read, may_write, tool, input,
              input_hash, model_ref, grant_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (id) DO NOTHING",
        call.id,
        call.workspace,
        call.run,
        call.token,
        call.on_behalf_of,
        call.grant.read,
        call.grant.write,
        call.tool,
        call.input,
        input_hash(&call.tool, &call.input),
        call.model_ref,
        call.app_grant
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Take a new call as far as it can go now.
pub async fn start(st: &AppState, call: NewCall) -> Result<CallState, CallError> {
    let mut connection = st.pg.acquire().await?;
    record(&mut connection, &call).await?;
    drop(connection);
    advance(st, call.id).await
}

async fn settle(
    st: &AppState,
    id: Uuid,
    status: &str,
    problem: Option<&str>,
) -> Result<(), CallError> {
    let mut tx = st.pg.begin().await?;
    sqlx::query!(
        "UPDATE ai_tool_calls SET status = $2, problem = $3, finished_at = now()
         WHERE id = $1 AND status IN ('proposed', 'waiting', 'allowed')",
        id,
        status,
        problem
    )
    .execute(&mut *tx)
    .await?;
    // A call that did not happen counts for nothing.
    sqlx::query!("DELETE FROM ai_writes WHERE call_id = $1", id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// The pending approval of a call, expiring it if its time passed.
async fn waiting(st: &AppState, id: Uuid) -> Result<Option<CallState>, CallError> {
    let found = sqlx::query!(
        r#"SELECT id, preview, expires_at > now() AS "live!",
                  (extract(epoch FROM expires_at) * 1000)::bigint AS "expires!"
           FROM ai_approvals WHERE call_id = $1 AND status = 'pending'"#,
        id
    )
    .fetch_optional(&st.pg)
    .await?;
    let Some(a) = found else { return Ok(None) };
    if !a.live {
        sqlx::query!(
            "UPDATE ai_approvals SET status = 'expired' WHERE id = $1 AND status = 'pending'",
            a.id
        )
        .execute(&st.pg)
        .await?;
        settle(st, id, "expired", Some("nobody decided in time")).await?;
        return Ok(Some(CallState::Expired));
    }
    Ok(Some(CallState::Waiting {
        approval: a.id,
        summary: a.preview["summary"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        expires_at: a.expires,
    }))
}

/// Run an allowed call. `Ok(false)`: what it touches changed; it is to be looked at again.
async fn execute(st: &AppState, call: &Call) -> Result<bool, CallError> {
    let registry = super::registry(st);
    let (Some(tool), Some(preview)) = (registry.get(&call.tool), &call.preview) else {
        settle(st, call.id, "failed", Some("there is no such tool")).await?;
        return Ok(true);
    };
    // Switched off since it was allowed.
    if !super::settings::load(st, call.workspace).await?.enabled {
        settle(st, call.id, "refused", Some(tools::Refusal::Off.words())).await?;
        return Ok(true);
    }
    match tool
        .run(&call.context(), &call.input, &preview.targets)
        .await
    {
        Ok(outcome) => {
            let outside = preview.effect == tools::Effect::Read
                && crate::outside::in_result(st, &call.context(), &call.tool, &outcome.result)
                    .await;
            sqlx::query!(
                "UPDATE ai_tool_calls
                 SET status = 'done', result = $2, undo = $3, outside = $4, finished_at = now()
                 WHERE id = $1 AND status = 'allowed'",
                call.id,
                outcome.result,
                outcome.undo,
                outside
            )
            .execute(&st.pg)
            .await?;
        }
        Err(ToolError::TargetChanged(what)) => {
            let mut tx = st.pg.begin().await?;
            // The approval, if there was one, was for what is no longer there.
            sqlx::query!(
                "UPDATE ai_approvals SET status = 'void'
                 WHERE call_id = $1 AND status = 'approved'",
                call.id
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!("DELETE FROM ai_writes WHERE call_id = $1", call.id)
                .execute(&mut *tx)
                .await?;
            sqlx::query!(
                "UPDATE ai_tool_calls SET status = 'proposed', problem = $2
                 WHERE id = $1 AND status = 'allowed'",
                call.id,
                what
            )
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(false);
        }
        Err(ToolError::Invalid(problem)) => settle(st, call.id, "failed", Some(&problem)).await?,
        Err(ToolError::Forbidden(problem)) => {
            settle(st, call.id, "refused", Some(&problem)).await?;
        }
        Err(ToolError::Unavailable(problem)) => return Err(CallError::Retry(problem)),
    }
    Ok(true)
}

/// Take a call as far as it can go now, and say where it stands.
pub async fn advance(st: &AppState, id: Uuid) -> Result<CallState, CallError> {
    let mut changed = 0;
    loop {
        let call = load(st, id).await?;
        let problem = || call.problem.clone().unwrap_or_default();
        match call.status.as_str() {
            "proposed" => {
                // Not offering the tool is not enough: a model can name it all the same.
                if let Some(run) = call.run
                    && super::workspace::removes(&call.tool)
                    && super::by_event::started(&st.pg, run).await?
                {
                    let why = "a run started by an event removes nothing";
                    settle(st, id, "refused", Some(why)).await?;
                    continue;
                }
                let registry = super::registry(st);
                let Some(tool) = registry.get(&call.tool) else {
                    settle(st, id, "failed", Some("there is no such tool")).await?;
                    continue;
                };
                match tool.preview(&call.context(), &call.input).await {
                    Ok(preview) => gate(st, &call, &preview).await?,
                    Err(ToolError::Forbidden(p)) => settle(st, id, "refused", Some(&p)).await?,
                    Err(ToolError::Invalid(p) | ToolError::TargetChanged(p)) => {
                        settle(st, id, "failed", Some(&p)).await?;
                    }
                    Err(ToolError::Unavailable(p)) => return Err(CallError::Retry(p)),
                }
            }
            "allowed" => {
                if !execute(st, &call).await? {
                    changed += 1;
                    if changed >= AGAIN {
                        settle(st, id, "failed", Some("it kept changing")).await?;
                    }
                }
            }
            "waiting" => {
                if let Some(state) = waiting(st, id).await? {
                    return Ok(state);
                }
                // Decided a moment ago: look again.
                if load(st, id).await?.status == "waiting" {
                    return Err(CallError::Retry("the approval is being decided".into()));
                }
            }
            "done" => {
                return Ok(CallState::Done {
                    result: call.result.unwrap_or_default(),
                });
            }
            "refused" => return Ok(CallState::Refused { problem: problem() }),
            "rejected" => {
                return Ok(CallState::Rejected {
                    reason: call.problem,
                });
            }
            "expired" => return Ok(CallState::Expired),
            "undone" => return Ok(CallState::Undone),
            _ => return Ok(CallState::Failed { problem: problem() }),
        }
    }
}
