//! The end of an agent session (a run): what was done, what was not, and what the agent says
//! it left open or is unsure of (TRK-444).
//!
//! `done` and `not_done` are read from the log of the run's calls, so they do not rest on the
//! agent's word. `reported` is the agent's own word, given through `report`; `null` when it
//! flagged nothing. The recap is for who may read the whole run, as its summary is.
//!
//! Owns: `Report` (the `report` tool), `of_runs`. Not allowed: changing anything but the run's
//! own `recap`.
use super::read::{input, unavailable};
use crate::state::AppState;
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value as J, json};
use std::collections::HashMap;
use tools::{ActingContext, Effect, Outcome, Preview, Target, Tool, ToolError, ToolSpec, UndoKind};
use uuid::Uuid;

/// The tool's name; its calls are left out of what a chat shows.
pub(super) const REPORT: &str = "report";

/// Most lines of each list, and most characters of a line.
const LINES: usize = 10;
const LINE: usize = 300;

pub(super) struct Report {
    st: AppState,
    spec: ToolSpec,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    #[serde(default)]
    not_done: Vec<String>,
    #[serde(default)]
    unsure: Vec<String>,
}

/// The lines as kept: trimmed, none empty, no more and no longer than allowed.
fn kept(lines: Vec<String>) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.trim().chars().take(LINE).collect::<String>())
        .filter(|l| !l.is_empty())
        .take(LINES)
        .collect()
}

impl Report {
    pub(super) fn new(st: &AppState) -> Self {
        let lines =
            |of: &str| json!({"type": "array", "items": {"type": "string"}, "description": of});
        Self {
            st: st.clone(),
            spec: ToolSpec {
                name: REPORT,
                description: "Tell the person what you left undone or are unsure of in this \
                              session. It is shown in the recap of the session. Call it before \
                              the final answer, only when there is something to say; calling it \
                              again replaces what was said.",
                input: json!({
                    "type": "object",
                    "properties": {
                        "not_done": lines("What was asked or meant and was not done, one short line each"),
                        "unsure": lines("What was done that the person should check, one short line each")
                    },
                    "additionalProperties": false
                }),
                strict: false,
                undo: UndoKind::None,
            },
        }
    }

    fn said(&self, ctx: &ActingContext, value: &J) -> Result<(Uuid, J), ToolError> {
        let Some(run) = ctx.run else {
            return Err(ToolError::Invalid(
                "there is no session to report on".into(),
            ));
        };
        let said: Said = input(value)?;
        let said = json!({ "not_done": kept(said.not_done), "unsure": kept(said.unsure) });
        Ok((run, said))
    }
}

#[async_trait]
impl Tool for Report {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn reads(&self) -> bool {
        true
    }

    async fn preview(&self, ctx: &ActingContext, value: &J) -> Result<Preview, ToolError> {
        self.said(ctx, value)?;
        // It changes nothing of the tracker's: it passes as a read does.
        Ok(Preview {
            summary: "Note what is left open".into(),
            effect: Effect::Read,
            rows: 0,
            targets: vec![],
        })
    }

    async fn run(
        &self,
        ctx: &ActingContext,
        value: &J,
        _expected: &[Target],
    ) -> Result<Outcome, ToolError> {
        let (run, said) = self.said(ctx, value)?;
        sqlx::query!("UPDATE ai_runs SET recap = $2 WHERE id = $1", run, said)
            .execute(&self.st.pg)
            .await
            .map_err(unavailable)?;
        Ok(Outcome {
            result: json!({ "noted": true }),
            undo: None,
        })
    }

    async fn undo(&self, _ctx: &ActingContext, _undo: &J) -> Result<(), ToolError> {
        Err(ToolError::Invalid("there is nothing to undo".into()))
    }
}

#[derive(sqlx::FromRow)]
struct Call {
    run_id: Uuid,
    id: Uuid,
    tool: String,
    status: String,
    summary: Option<String>,
}

/// The recap of each of `runs`. Calls still going or waiting for a person are in neither list.
pub(super) async fn of_runs(st: &AppState, runs: &[Uuid]) -> sqlx::Result<HashMap<Uuid, J>> {
    let registry = super::registry(st);
    let said: Vec<(Uuid, Option<J>)> =
        sqlx::query_as("SELECT id, recap FROM ai_runs WHERE id = ANY($1)")
            .bind(runs)
            .fetch_all(&st.pg)
            .await?;
    let calls: Vec<Call> = sqlx::query_as(
        "SELECT run_id, id, tool, status, preview->>'summary' AS summary
         FROM ai_tool_calls WHERE run_id = ANY($1) ORDER BY created_at, id",
    )
    .bind(runs)
    .fetch_all(&st.pg)
    .await?;
    let mut lists: HashMap<Uuid, (Vec<J>, Vec<J>)> = HashMap::new();
    for c in calls {
        // Only what would have changed something; a name the model made up is not a change.
        if registry.get(&c.tool).is_none_or(|t| t.reads()) {
            continue;
        }
        let (done, not_done) = lists.entry(c.run_id).or_default();
        let mut line = json!({ "call_id": c.id, "tool": c.tool, "summary": c.summary });
        match c.status.as_str() {
            "done" => done.push(line),
            "refused" | "rejected" | "expired" | "failed" | "undone" => {
                line["status"] = json!(c.status);
                not_done.push(line);
            }
            _ => {}
        }
    }
    Ok(said
        .into_iter()
        .map(|(run, reported)| {
            let (done, not_done) = lists.remove(&run).unwrap_or_default();
            let recap = json!({ "done": done, "not_done": not_done, "reported": reported });
            (run, recap)
        })
        .collect())
}
