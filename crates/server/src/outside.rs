//! Text written outside the workspace (mail, Slack, Sentry, a forge): which rows hold
//! it, and whether a run has read any. After it has, its writes wait for a person.
//!
//! Owns: `mark`, `in_result`, `read_in_chat`. Table: `outside_rows`.
//! Not allowed: deciding a call (that is the gate).
use crate::state::AppState;
use model::ModelKind;
use serde_json::Value as J;
use sqlx::PgConnection;
use tools::ActingContext;
use uuid::Uuid;

/// Remember that `row` was written with text from outside.
pub async fn mark(st: &AppState, workspace: Uuid, row: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO outside_rows (workspace_id, row_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        workspace,
        row
    )
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// Whether this run, or an earlier one of its chat, has read text from outside.
pub async fn read_in_chat(tx: &mut PgConnection, run: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(
             SELECT 1 FROM ai_runs this
             JOIN ai_runs r ON coalesce(r.chat, r.id) = coalesce(this.chat, this.id)
             JOIN ai_tool_calls c ON c.run_id = r.id
             WHERE this.id = $1 AND c.outside) AS "read!""#,
        run
    )
    .fetch_one(tx)
    .await
}

/// The rows a result names, by `identifier` (issues) or `id`.
fn named<'a>(value: &'a J, identifiers: &mut Vec<&'a str>, ids: &mut Vec<Uuid>) {
    match value {
        J::Array(all) => all.iter().for_each(|v| named(v, identifiers, ids)),
        J::Object(map) => {
            for (key, v) in map {
                match (key.as_str(), v.as_str()) {
                    ("identifier", Some(s)) => identifiers.push(s),
                    ("id", Some(s)) => ids.extend(s.parse::<Uuid>().ok()),
                    _ => named(v, identifiers, ids),
                }
            }
        }
        _ => {}
    }
}

/// Whether what `tool` answered holds text from outside. When it cannot be told, it does.
pub async fn in_result(st: &AppState, ctx: &ActingContext, tool: &str, result: &J) -> bool {
    // A pull request, and the titles and branch names linked to an issue, can come from a fork.
    // A checkpoint is written over a key, from whatever its session read.
    let linked = |key: &str| result[key].as_array().is_some_and(|a| !a.is_empty());
    if tool == "get_pull_request" || linked("links") || linked("branches") || linked("checkpoints")
    {
        return true;
    }
    // A cut result is only text: what it names cannot be read off it.
    if result["truncated"] == true && result["text"].is_string() {
        return true;
    }
    let (mut identifiers, mut ids) = (vec![], vec![]);
    named(result, &mut identifiers, &mut ids);
    if identifiers.is_empty() && ids.is_empty() {
        return false;
    }
    match holds(st, ctx, &identifiers, ids).await {
        Ok(found) => found,
        Err(e) => {
            tracing::warn!(error = %e, "where a result's text came from could not be told");
            true
        }
    }
}

async fn holds(
    st: &AppState,
    ctx: &ActingContext,
    identifiers: &[&str],
    mut ids: Vec<Uuid>,
) -> Result<bool, String> {
    let acting = sync_server::AuthCtx {
        user_id: ctx.on_behalf_of,
        workspace_id: ctx.workspace,
        scopes: sync_server::Scopes::READ_ONLY,
        system: false,
        token: None,
    };
    let seen = crate::api::view(st, &acting)
        .await
        .map_err(|e| e.1.to_string())?;
    if !identifiers.is_empty() {
        ids.extend(
            seen.of(ModelKind::Issue)
                .filter(|row| {
                    let own = crate::api::identifier(&seen, row);
                    identifiers.iter().any(|i| own.eq_ignore_ascii_case(i))
                })
                .map(|row| row.id),
        );
    }
    sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM outside_rows
             WHERE workspace_id = $1 AND row_id = ANY($2)) AS "found!""#,
        ctx.workspace,
        &ids
    )
    .fetch_one(&st.pg)
    .await
    .map_err(|e| e.to_string())
}
