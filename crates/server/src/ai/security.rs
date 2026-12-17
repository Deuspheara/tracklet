//! What the AI's defences stopped, counted for each workspace from the log of calls: calls
//! refused, approvals a person rejected, and runs that read text from outside. Nothing more is
//! stored, and nothing of what was asked or answered is read.
//!
//! Owns: `peak`, `report`, `run` (`--ai-security [days]`). Reads: `ai_tool_calls`,
//! `workspaces_index`.
//! Not allowed: naming a workspace in what is mailed; reading a call's input or result.
use crate::state::AppState;
use sqlx::PgPool;

/// The operator's command that prints the counts.
pub const FLAG: &str = "--ai-security";
/// Calls refused or rejected in one workspace in an hour that make a peak.
const STOPPED_PEAK: i64 = 20;
/// Runs of one workspace reading outside text in an hour that make a peak.
const OUTSIDE_PEAK: i64 = 50;

struct Counts {
    workspace: String,
    refused: i64,
    rejected: i64,
    outside_runs: i64,
}

/// The workspaces with something to count in the last `hours`.
async fn counts(pg: &PgPool, hours: i32) -> sqlx::Result<Vec<Counts>> {
    // A call finishes at most an approval's life (7 days) after it was made: looking that much
    // further back lets the index on (workspace_id, created_at) do the work.
    sqlx::query_as!(
        Counts,
        r#"SELECT w.slug AS workspace, c.refused AS "refused!", c.rejected AS "rejected!",
                  c.outside_runs AS "outside_runs!"
           FROM workspaces_index w
           CROSS JOIN LATERAL (
               SELECT count(*) FILTER (WHERE status = 'refused') AS refused,
                      count(*) FILTER (WHERE status = 'rejected') AS rejected,
                      count(DISTINCT run_id) FILTER (WHERE outside) AS outside_runs
               FROM ai_tool_calls
               WHERE workspace_id = w.workspace_id
                 AND created_at > now() - make_interval(hours => $1, days => 8)
                 AND finished_at > now() - make_interval(hours => $1)
           ) c
           WHERE c.refused + c.rejected + c.outside_runs > 0
           ORDER BY w.slug"#,
        hours
    )
    .fetch_all(pg)
    .await
}

/// The words of the alert, when a workspace passed a peak in the last hour.
pub async fn peak(pg: &PgPool) -> sqlx::Result<Option<String>> {
    let over = counts(pg, 1)
        .await?
        .iter()
        .filter(|c| c.refused + c.rejected >= STOPPED_PEAK || c.outside_runs >= OUTSIDE_PEAK)
        .count();
    Ok((over > 0).then(|| {
        format!(
            "Workspaces with an unusual hour for the AI agent: {over} (many calls refused or \
             rejected, or many runs reading outside text). `server {FLAG} 1` shows the counts."
        )
    }))
}

/// The counts of the last `days`, one line for each workspace.
pub async fn report(pg: &PgPool, days: i32) -> sqlx::Result<Vec<String>> {
    let mut lines = vec!["workspace\trefused\trejected\truns_with_outside_text".to_string()];
    lines.extend(counts(pg, days.saturating_mul(24)).await?.iter().map(|c| {
        format!(
            "{}\t{}\t{}\t{}",
            c.workspace, c.refused, c.rejected, c.outside_runs
        )
    }));
    Ok(lines)
}

/// `--ai-security [days]`, 30 days without.
pub async fn run(st: &AppState, args: &[String]) -> anyhow::Result<()> {
    let days = match args {
        [_] => Some(30),
        [_, n] => n.parse().ok().filter(|n| (1..=3650).contains(n)),
        _ => None,
    };
    let days = days.ok_or_else(|| anyhow::anyhow!("usage: server {FLAG} [days]"))?;
    for line in report(&st.pg, days).await? {
        println!("{line}");
    }
    Ok(())
}
