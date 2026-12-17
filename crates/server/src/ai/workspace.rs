//! The tracker's own tools for the agent: the ones agents connected over MCP have, called on
//! this server's public API as the person the run is for, so that their rights bound every call.
//! Each still goes through the pipeline: reading passes, a change counts toward the limits of
//! what may happen without asking, and removing always asks.
//!
//! Owns: `WorkspaceTool`, `all`. Tables: `ai_tool_calls.attempted_at`, short-lived
//! `api_tokens` of kind `run`.
//! Not allowed: acting twice for one call; a key that outlives its call.
use super::boards;
use super::diff;
use super::read::{self, unavailable};
use crate::api::view;
use crate::state::{AppState, hash_token, new_token};
use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, header},
};
use model::Row;
use serde_json::{Map, Value as J, json};
use std::sync::{Arc, OnceLock};
use tools::{ActingContext, Effect, Outcome, Preview, Target, Tool, ToolError, ToolSpec, UndoKind};
use tower::ServiceExt as _;

const READING: &[&str] = &[
    "search_issues",
    "list_teams",
    "list_labels",
    "list_members",
    "list_projects",
    "list_project_updates",
    "list_cycles",
    "list_initiatives",
    "list_initiative_updates",
    "list_views",
    "list_dashboards",
    "dashboard_options",
    "list_documents",
    "get_document",
];

const WRITING: &[(&str, &str)] = &[
    ("create_issue", "Create an issue"),
    ("update_issue", "Change"),
    ("comment", "Comment on"),
    ("move_state", "Move"),
    ("relate_issues", "Relate"),
    ("unrelate_issues", "Remove a relation of"),
    ("create_dashboard", "Create a dashboard"),
    ("update_dashboard", "Change a dashboard"),
    ("create_label", "Create a label"),
    ("create_project", "Create a project"),
    ("update_project", "Change a project"),
    ("create_milestone", "Create a milestone"),
    ("update_milestone", "Change a milestone"),
    ("post_project_update", "Post a project update"),
    ("create_cycle", "Create a cycle"),
    ("update_cycle", "Change a cycle"),
    ("create_document", "Create a document"),
    ("update_document", "Change a document"),
    ("create_initiative", "Create an initiative"),
    ("update_initiative", "Change an initiative"),
    (
        "add_project_to_initiative",
        "Add a project to an initiative",
    ),
    ("post_initiative_update", "Post an initiative update"),
];

const REMOVING: &[(&str, &str)] = &[
    ("archive_issue", "Archive or restore"),
    ("delete_issue", "Delete or restore"),
    ("archive_document", "Archive a document"),
];

/// Longest answer handed to the model, in characters.
const ANSWER: usize = 24_000;

#[derive(Clone, Copy)]
enum Kind {
    Read,
    Write(&'static str),
    Remove(&'static str),
}

fn kind(name: &str) -> Option<Kind> {
    let said = |list: &'static [(&str, &'static str)]| list.iter().find(|(n, _)| *n == name);
    if READING.contains(&name) {
        return Some(Kind::Read);
    }
    said(WRITING)
        .map(|(_, words)| Kind::Write(words))
        .or_else(|| said(REMOVING).map(|(_, words)| Kind::Remove(words)))
}

/// The tools as described, worked out once.
fn specs() -> &'static [(ToolSpec, Kind)] {
    static SPECS: OnceLock<Vec<(ToolSpec, Kind)>> = OnceLock::new();
    SPECS.get_or_init(|| {
        ::mcp::catalog()
            .into_iter()
            .filter_map(|(name, description, mut input)| {
                let kind = kind(&name)?;
                if let Some(schema) = input.as_object_mut() {
                    schema.remove("$schema");
                    schema.remove("title");
                }
                let dashboard = boards::is(&name);
                let spec = ToolSpec {
                    // Kept for as long as the server runs, as the list is built only once.
                    name: String::leak(name),
                    description: String::leak(description),
                    input,
                    strict: false,
                    undo: match name_is(kind, "Create an issue") || dashboard {
                        true => UndoKind::Inverse,
                        false => UndoKind::None,
                    },
                };
                Some((spec, kind))
            })
            .collect()
    })
}

/// Whether `name` is one of these tools and removes something.
pub(super) fn removes(name: &str) -> bool {
    matches!(kind(name), Some(Kind::Remove(_)))
}

/// Whether `name` is one of these tools and changes something.
pub(super) fn writes(name: &str) -> bool {
    matches!(kind(name), Some(Kind::Write(_) | Kind::Remove(_)))
}

fn name_is(kind: Kind, words: &str) -> bool {
    matches!(kind, Kind::Write(w) if w == words)
}

pub(super) struct WorkspaceTool {
    st: AppState,
    spec: &'static ToolSpec,
    kind: Kind,
}

/// Every one of them.
pub(super) fn all(st: &AppState) -> impl Iterator<Item = Arc<dyn Tool>> + '_ {
    specs().iter().map(|(spec, kind)| {
        Arc::new(WorkspaceTool {
            st: st.clone(),
            spec,
            kind: *kind,
        }) as Arc<dyn Tool>
    })
}

/// What marks a call as having read or changed the workspace at large: what it said is shown to
/// the person it was done for only.
fn private(ctx: &ActingContext) -> Target {
    Target {
        kind: "workspace".into(),
        id: ctx.workspace.to_string(),
        version: None,
    }
}

/// One line per thing sent, so that whoever approves reads exactly what will be done.
fn lines(input: &J) -> String {
    let said = |value: &J| match value {
        J::String(s) => s.clone(),
        other => other.to_string(),
    };
    input
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| format!("{}: {}", k.replace('_', " "), said(v)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A member's address stays on the server: the model and the call log get names and ids. Finding
/// someone by address still works, as the tool matches it before answering.
fn without_addresses(value: &mut J) {
    match value {
        J::Object(map) => {
            map.remove("email");
            map.values_mut().for_each(without_addresses);
        }
        J::Array(items) => items.iter_mut().for_each(without_addresses),
        _ => {}
    }
}

/// `value` made short enough to send: long lists lose their ends, long text is cut.
fn fitted(mut value: J) -> J {
    for _ in 0..12 {
        if value.to_string().len() <= ANSWER {
            return value;
        }
        let longest = value.as_object().and_then(|map| {
            map.iter()
                .filter(|(_, v)| v.as_array().is_some_and(|a| a.len() > 1))
                .max_by_key(|(_, v)| v.to_string().len())
                .map(|(k, _)| k.clone())
        });
        let Some(key) = longest else { break };
        if let Some(list) = value[&key].as_array_mut() {
            list.truncate(list.len() / 2);
        }
        value["truncated"] = json!(true);
    }
    let cut: String = value.to_string().chars().take(ANSWER).collect();
    if cut.len() < value.to_string().len() {
        json!({ "truncated": true, "text": cut })
    } else {
        value
    }
}

impl WorkspaceTool {
    /// The fingerprint of `row` for this call.
    async fn seen(&self, ctx: &ActingContext, row: &Row, input: &J) -> Result<String, ToolError> {
        let v = view(&self.st, &read::auth(ctx))
            .await
            .map_err(|e| unavailable(e.1))?;
        Ok(diff::fingerprint(&v, row, self.spec.name, input))
    }

    /// Refuse to act if the issue is no longer as `expected` shows it. A call shown before
    /// issues had a fingerprint has none to compare.
    async fn unchanged(
        &self,
        ctx: &ActingContext,
        input: &J,
        expected: &[Target],
    ) -> Result<(), ToolError> {
        let shown = expected.iter().find(|t| t.kind == "issue");
        let (Some(shown), Some(named)) = (shown, input["issue"].as_str()) else {
            return Ok(());
        };
        let Some(version) = &shown.version else {
            return Ok(());
        };
        let (row, identifier) = read::issue(&self.st, ctx, named).await?;
        if row.id.to_string() == shown.id && *version == self.seen(ctx, &row, input).await? {
            return Ok(());
        }
        Err(ToolError::TargetChanged(format!(
            "{identifier} changed since it was shown"
        )))
    }

    /// A key made for this call, which `unkey` removes after it.
    async fn key(&self, ctx: &ActingContext, write: bool) -> Result<(String, Vec<u8>), ToolError> {
        let token = new_token("tlr");
        let hash = hash_token(&token);
        let scopes = if write && ctx.grant.write {
            "read write comment"
        } else {
            "read"
        };
        // The key or connected app the call was made with: what the run key writes is theirs
        // (`change_origins`). A revoked app's grant is gone, and its call cannot act.
        sqlx::query!(
            "INSERT INTO api_tokens
                 (token_hash, account_id, workspace_id, kind, scopes, name, expires_at,
                  grant_id, origin_token, call_id)
             SELECT $1, $2, $3, 'run', $4, 'agent run', now() + interval '5 minutes',
                    c.grant_id, CASE WHEN c.grant_id IS NULL THEN c.token_id END, wanted.id
             FROM (SELECT $5::uuid AS id) wanted
             LEFT JOIN ai_tool_calls c ON c.id = wanted.id",
            hash,
            ctx.on_behalf_of,
            ctx.workspace,
            scopes,
            ctx.call
        )
        .execute(&self.st.pg)
        .await
        .map_err(unavailable)?;
        Ok((token, hash))
    }

    async fn unkey(&self, hash: Vec<u8>) {
        if let Err(e) = sqlx::query!("DELETE FROM api_tokens WHERE token_hash = $1", hash)
            .execute(&self.st.pg)
            .await
        {
            // It still ends by itself within minutes.
            tracing::warn!(error = %e, "a run's key was not removed");
        }
    }

    /// Ask this server's tools endpoint, with a key made for this call and removed after it.
    async fn ask(&self, ctx: &ActingContext, name: &str, input: &J) -> Result<J, ToolError> {
        let (token, hash) = self.key(ctx, !matches!(self.kind, Kind::Read)).await?;
        let answer = self.send(ctx, &token, name, input).await;
        self.unkey(hash).await;
        answer
    }

    /// The charts asked for with their figures, as the person would see them.
    async fn drawn(&self, ctx: &ActingContext, tiles: &J) -> Result<J, ToolError> {
        let (token, hash) = self.key(ctx, false).await?;
        let answer = boards::drawn(&self.st, ctx, &token, tiles).await;
        self.unkey(hash).await;
        let (status, answer) = answer?;
        if status.is_success() {
            return Ok(answer);
        }
        let said = answer["error"]
            .as_str()
            .unwrap_or("the charts were refused");
        Err(refused(&format!("Tracklet returned {status}: {said}")))
    }

    async fn send(
        &self,
        ctx: &ActingContext,
        token: &str,
        name: &str,
        input: &J,
    ) -> Result<J, ToolError> {
        let api = Router::new()
            .merge(crate::api::routes())
            .merge(crate::api_projects::routes())
            .merge(crate::api_agent::routes())
            .merge(crate::api_planning::routes());
        let server = crate::mcp::with_mcp(api, self.st.clone()).with_state(self.st.clone());
        let arguments = input.as_object().cloned().unwrap_or_else(Map::new);
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": arguments },
        });
        let request = Request::post(format!("/mcp?workspace={}", ctx.workspace))
            .header(header::HOST, "localhost")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .body(Body::from(body.to_string()))
            .map_err(unavailable)?;
        let response = match server.oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
        let bytes = axum::body::to_bytes(response.into_body(), 12 * 1024 * 1024)
            .await
            .map_err(unavailable)?;
        let answer: J = serde_json::from_slice(&bytes).map_err(unavailable)?;
        if let Some(message) = answer["error"]["message"].as_str() {
            return Err(refused(message));
        }
        let text = answer["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        if answer["result"]["isError"] == true {
            return Err(refused(text));
        }
        Ok(serde_json::from_str(text).unwrap_or_else(|_| json!({ "text": text })))
    }
}

/// The server's refusal, as the pipeline understands it.
fn refused(message: &str) -> ToolError {
    match message.strip_prefix("Tracklet returned ") {
        Some(rest) if rest.starts_with("403") => ToolError::Forbidden(rest[3..].trim().into()),
        Some(rest) if rest.starts_with('5') || rest.starts_with("429") => {
            ToolError::Unavailable(format!("the tracker answered {rest}"))
        }
        Some(rest) => ToolError::Invalid(
            rest.split_once(": ")
                .map_or(rest, |(_, said)| said)
                .to_string(),
        ),
        None => ToolError::Invalid(message.to_string()),
    }
}

#[async_trait]
impl Tool for WorkspaceTool {
    fn spec(&self) -> &ToolSpec {
        self.spec
    }

    async fn preview(&self, ctx: &ActingContext, input: &J) -> Result<Preview, ToolError> {
        let mut targets = vec![private(ctx)];
        let (words, effect) = match self.kind {
            Kind::Read => {
                let words = self.spec.name.replace('_', " ");
                let mut chars = words.chars();
                let first = chars.next().map(|c| c.to_ascii_uppercase());
                return Ok(Preview {
                    summary: first.into_iter().chain(chars).collect(),
                    effect: Effect::Read,
                    rows: 0,
                    targets,
                });
            }
            Kind::Write(words) => (words, Effect::Write),
            Kind::Remove(words) => (words, Effect::Destructive),
        };
        if boards::is(self.spec.name) {
            let before = boards::standing(&self.st, ctx, self.spec.name, input).await?;
            // A new dashboard without charts gets the starting ones: they are shown too.
            let drawn = match &input["tiles"] {
                J::Null if before.is_some() => None,
                tiles => Some(self.drawn(ctx, tiles).await?),
            };
            targets.extend(before.as_ref().map(boards::target));
            return Ok(Preview {
                summary: boards::shown(input, before.as_ref(), drawn.as_ref()),
                effect,
                rows: 1,
                targets,
            });
        }
        let mut details = input.clone();
        // One tool removes and brings back: say which this is.
        let words = match input["restore"].as_bool() {
            Some(true) => "Restore",
            _ => match self.spec.name {
                "delete_issue" => "Delete",
                "archive_issue" => "Archive",
                _ => words,
            },
        };
        if let Some(map) = details.as_object_mut() {
            map.remove("restore");
        }
        let mut first = words.to_string();
        // An issue is named by its identifier and title, so that nobody approves the wrong one.
        if let Some(named) = input["issue"].as_str() {
            let (row, identifier) = read::issue(&self.st, ctx, named).await?;
            first = format!("{words} {identifier} “{}”", row.str("title"));
            targets.push(Target {
                kind: "issue".into(),
                id: row.id.to_string(),
                version: Some(self.seen(ctx, &row, input).await?),
            });
            if let Some(map) = details.as_object_mut() {
                map.remove("issue");
            }
        }
        let details = lines(&details);
        let summary = match details.is_empty() {
            true => first,
            false => format!("{first}\n{details}"),
        };
        Ok(Preview {
            summary,
            effect,
            rows: 1,
            targets,
        })
    }

    async fn run(
        &self,
        ctx: &ActingContext,
        input: &J,
        expected: &[Target],
    ) -> Result<Outcome, ToolError> {
        let mut before = None;
        if !matches!(self.kind, Kind::Read) {
            // Marked before acting: after a crash it is not tried again.
            let marked = sqlx::query!(
                "UPDATE ai_tool_calls SET attempted_at = now()
                 WHERE id = $1 AND attempted_at IS NULL",
                ctx.call
            )
            .execute(&self.st.pg)
            .await
            .map_err(unavailable)?;
            if marked.rows_affected() == 0 {
                return Err(ToolError::Invalid(
                    "it was cut off and may have been done: look before asking again".into(),
                ));
            }
            // Looked at again just before acting. Marked first, so that a call that was done
            // and tried again is told so, not that its issue changed.
            let mut looked = self.unchanged(ctx, input, expected).await;
            if looked.is_ok() && boards::is(self.spec.name) {
                looked = async {
                    before = boards::standing(&self.st, ctx, self.spec.name, input).await?;
                    before
                        .as_ref()
                        .map_or(Ok(()), |b| boards::unchanged(b, expected))
                }
                .await;
            }
            if let Err(e) = looked {
                sqlx::query!(
                    "UPDATE ai_tool_calls SET attempted_at = NULL WHERE id = $1",
                    ctx.call
                )
                .execute(&self.st.pg)
                .await
                .map_err(unavailable)?;
                return Err(e);
            }
        }
        let mut answer = self.ask(ctx, self.spec.name, input).await?;
        without_addresses(&mut answer);
        let undo = if boards::is(self.spec.name) {
            match answer["id"].as_str() {
                Some(id) => Some(boards::undo_of(&self.st, ctx, id, before.as_ref()).await?),
                None => None,
            }
        } else {
            (self.spec.undo == UndoKind::Inverse)
                .then(|| {
                    answer["identifier"]
                        .as_str()
                        .or_else(|| answer["issue"]["identifier"].as_str())
                        .map(|issue| json!({ "issue": issue }))
                })
                .flatten()
        };
        Ok(Outcome {
            result: fitted(answer),
            undo,
        })
    }

    /// A created issue is deleted again; it can still be restored for a month.
    async fn undo(&self, ctx: &ActingContext, undo: &J) -> Result<(), ToolError> {
        if self.spec.undo != UndoKind::Inverse {
            return Err(ToolError::Invalid("this cannot be undone".into()));
        }
        if boards::is(self.spec.name) {
            return boards::undo(&self.st, ctx, undo).await;
        }
        // Only if nobody else has worked on it since (TRK-442).
        if let Some(named) = undo["issue"].as_str() {
            let (issue, identifier) = read::issue(&self.st, ctx, named).await?;
            let touched =
                crate::web::journal::created_then_touched(&self.st, ctx.workspace, &issue)
                    .await
                    .map_err(|e| unavailable(e.1))?;
            if touched {
                return Err(ToolError::TargetChanged(format!(
                    "someone else has worked on {identifier} since: open it to decide"
                )));
            }
        }
        self.ask(ctx, "delete_issue", undo).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_tool_exists_among_those_of_mcp() {
        let found: Vec<&str> = specs().iter().map(|(s, _)| s.name).collect();
        let listed = READING
            .iter()
            .copied()
            .chain(WRITING.iter().chain(REMOVING).map(|(n, _)| *n));
        for name in listed {
            assert!(found.contains(&name), "{name} is not an MCP tool");
        }
    }

    /// To assign someone, the assistant first finds their id; that asks no one (TRK-202).
    #[test]
    fn finding_people_and_agents_is_reading() {
        assert!(matches!(kind("list_members"), Some(Kind::Read)));
        assert!(specs().iter().any(|(s, _)| s.name == "list_members"));
    }

    #[test]
    fn a_long_answer_keeps_its_shape() {
        let issues: Vec<J> = (0..2_000).map(|n| json!({ "identifier": n })).collect();
        let short = fitted(json!({ "issues": issues, "total": 2_000 }));
        assert!(short.to_string().len() <= ANSWER);
        assert_eq!(short["truncated"], true);
        assert_eq!(short["total"], 2_000);
        assert!(!short["issues"].as_array().unwrap().is_empty());
    }

    #[test]
    fn refusals_are_told_apart() {
        assert!(matches!(
            refused("Tracklet returned 403 Forbidden: members only"),
            ToolError::Forbidden(_)
        ));
        assert!(matches!(
            refused("Tracklet returned 500 Internal Server Error: x"),
            ToolError::Unavailable(_)
        ));
        match refused("Tracklet returned 404 Not Found: issue not found") {
            ToolError::Invalid(said) => assert_eq!(said, "issue not found"),
            other => panic!("{other}"),
        }
    }
}
