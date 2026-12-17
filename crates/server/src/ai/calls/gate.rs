//! Deciding a proposed call, and asking a person: in one transaction that holds the person's
//! lock, so that parallel calls are counted one after another.
//!
//! Owns: `gate`, `ask`, `count`. Tables: `ai_gate_locks`, `ai_writes`, `ai_grants`,
//! `ai_approvals`.
//! Not allowed: running anything.
use super::{APPROVAL_DAYS, Call, CallError};
use crate::state::AppState;
use serde_json::json;
use sqlx::PgConnection;
use tools::{BatchGrant, Decision, Effect, Gate, Preview, Written};
use uuid::Uuid;

/// Ask a person about `preview` of `call`.
pub(super) async fn ask(
    tx: &mut PgConnection,
    call: &Call,
    preview: &Preview,
    why: &str,
) -> Result<Uuid, CallError> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO ai_approvals
             (id, call_id, workspace_id, requested_for, why, preview, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(days => $7))",
        id,
        call.id,
        call.workspace,
        call.on_behalf_of,
        why,
        json!(preview),
        APPROVAL_DAYS
    )
    .execute(&mut *tx)
    .await?;
    // What let it through before, if it is being asked again, no longer counts.
    sqlx::query!(
        "UPDATE ai_tool_calls
         SET status = 'waiting', preview = $2, unasked = NULL, approval_id = NULL
         WHERE id = $1",
        call.id,
        json!(preview)
    )
    .execute(tx)
    .await?;
    Ok(id)
}

pub(super) async fn count(
    tx: &mut PgConnection,
    call: &Call,
    rows: u32,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO ai_writes (call_id, workspace_id, user_id, run_id, token_id, rows)
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (call_id) DO NOTHING",
        call.id,
        call.workspace,
        call.on_behalf_of,
        call.run,
        call.token,
        i32::try_from(rows).unwrap_or(i32::MAX)
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Decide a proposed call, in one transaction that holds the person's lock: parallel calls are
/// counted one after another.
pub(super) async fn gate(st: &AppState, call: &Call, preview: &Preview) -> Result<(), CallError> {
    let settings = crate::ai::settings::load(st, call.workspace).await?;
    let mut policy = settings.policy();
    let mut tx = st.pg.begin().await?;
    sqlx::query!(
        "INSERT INTO ai_gate_locks (workspace_id, user_id) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
        call.workspace,
        call.on_behalf_of
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "SELECT user_id FROM ai_gate_locks WHERE workspace_id = $1 AND user_id = $2 FOR UPDATE",
        call.workspace,
        call.on_behalf_of
    )
    .fetch_one(&mut *tx)
    .await?;
    let still = sqlx::query_scalar!(
        "SELECT status FROM ai_tool_calls WHERE id = $1 FOR UPDATE",
        call.id
    )
    .fetch_one(&mut *tx)
    .await?;
    if still != "proposed" {
        return Ok(());
    }
    // A run counts all it wrote; a key without a run, what it wrote in the hour. A connected
    // app is counted by its grant: its tokens are replaced at every refresh.
    let counted = sqlx::query!(
        r#"SELECT
             coalesce(sum(w.rows) FILTER (WHERE w.created_at > now() - interval '1 hour'), 0)
                 AS "window!",
             coalesce(sum(w.rows) FILTER (WHERE
                 CASE WHEN $3::uuid IS NOT NULL THEN w.run_id = $3
                      WHEN $5::uuid IS NOT NULL
                          THEN c.grant_id = $5 AND w.created_at > now() - interval '1 hour'
                      ELSE w.token_id = $4 AND w.created_at > now() - interval '1 hour' END), 0)
                 AS "run!"
           FROM ai_writes w LEFT JOIN ai_tool_calls c ON c.id = w.call_id
           WHERE w.workspace_id = $1 AND w.user_id = $2"#,
        call.workspace,
        call.on_behalf_of,
        call.run,
        call.token,
        call.app_grant
    )
    .fetch_one(&mut *tx)
    .await?;
    let written = Written {
        in_run: u32::try_from(counted.run).unwrap_or(u32::MAX),
        in_window: u32::try_from(counted.window).unwrap_or(u32::MAX),
    };
    let grants: Vec<BatchGrant> = sqlx::query!(
        r#"SELECT approval_id, run_id, tool, rows_left,
                  (extract(epoch FROM expires_at) * 1000)::bigint AS "expires!"
           FROM ai_grants WHERE run_id = $1 AND rows_left > 0 FOR UPDATE"#,
        call.run
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|g| BatchGrant {
        approval: g.approval_id,
        run: g.run_id,
        tool: g.tool,
        rows_left: u32::try_from(g.rows_left).unwrap_or(0),
        expires_at: g.expires,
    })
    .collect();
    let now = sqlx::query_scalar!(r#"SELECT (extract(epoch FROM now()) * 1000)::bigint AS "now!""#)
        .fetch_one(&mut *tx)
        .await?;
    // Read by this run, or earlier in its chat: the model still has the text.
    if let Some(run) = call.run {
        policy.read_outside = crate::outside::read_in_chat(&mut tx, run).await?;
    }
    // A dashboard is seen by the whole workspace: a person says yes to each.
    // No batch covers one either (`decide` refuses to make one).
    policy.confirm_writes |= crate::ai::boards::is(&call.tool);
    // Counted here, under the lock, so that parallel creations do not all pass.
    if call.tool == crate::ai::boards::CREATE
        && crate::ai::boards::spent(&mut tx, call.run, call.id).await?
    {
        sqlx::query!(
            "UPDATE ai_tool_calls
             SET status = 'refused', preview = $2, problem = $3, finished_at = now()
             WHERE id = $1",
            call.id,
            json!(preview),
            "a run creates at most 3 dashboards"
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    policy.odd_text = tools::odd(&call.input, &settings.known_hosts(st));
    let decision =
        Gate { policy }.decide(&call.context(), &call.tool, preview, written, &grants, now);
    match decision {
        Decision::Allow { from } => {
            if preview.effect != Effect::Read {
                count(&mut tx, call, preview.rows).await?;
            }
            sqlx::query!(
                "UPDATE ai_tool_calls SET unasked = $2, approval_id = $3 WHERE id = $1",
                call.id,
                from.is_none(),
                from
            )
            .execute(&mut *tx)
            .await?;
            if let Some(grant) = from {
                sqlx::query!(
                    "UPDATE ai_grants SET rows_left = rows_left - $2 WHERE approval_id = $1",
                    grant,
                    i32::try_from(preview.rows).unwrap_or(i32::MAX)
                )
                .execute(&mut *tx)
                .await?;
            }
            sqlx::query!(
                "UPDATE ai_tool_calls SET status = 'allowed', preview = $2 WHERE id = $1",
                call.id,
                json!(preview)
            )
            .execute(&mut *tx)
            .await?;
        }
        Decision::Ask(why) => {
            let why = serde_json::to_value(why).unwrap_or_default();
            ask(&mut tx, call, preview, why.as_str().unwrap_or("limit")).await?;
        }
        Decision::Deny(refusal) => {
            sqlx::query!(
                "UPDATE ai_tool_calls
                 SET status = 'refused', preview = $2, problem = $3, finished_at = now()
                 WHERE id = $1",
                call.id,
                json!(preview),
                refusal.words()
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
