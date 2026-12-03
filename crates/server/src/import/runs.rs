//! Imports started from the apps (ADR 0031): an admin signed in as themselves starts a Jira import
//! (its API with a token, or its CSV export), then follows it. A run is a task of this server, not
//! a workflow, so the token never leaves its memory; `import_runs` keeps who, when, how it went
//! and the report, never the token. One run at a time per workspace, two on the server.
//!
//! Owns: `POST /workspaces/{id}/imports/jira`, `GET /workspaces/{id}/imports`,
//! `GET /workspaces/{id}/imports/{run}`. Tables: `import_runs`.
//! Not allowed: storing, logging or answering with a credential; calling an address that did not
//! pass the private-address check.
use super::jira::{self, Credentials, Limits};
use crate::integrations::allow;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value as J, json};
use std::time::Duration;
use uuid::Uuid;

/// Largest request: an export of a few thousand issues.
const BODY_MAX: usize = 24 << 20;
/// Runs on this server at once.
const AT_ONCE: i64 = 2;
/// Runs one person may start in an hour.
const PER_HOUR: i64 = 10;
/// A run still marked running after this long was cut short by a stopped server.
const STALE_MINUTES: i32 = 60;
const TIMEOUT: Duration = Duration::from_secs(60);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/workspaces/{id}/imports/jira",
            post(start_jira).layer(DefaultBodyLimit::max(BODY_MAX)),
        )
        .route("/workspaces/{id}/imports", get(list))
        .route("/workspaces/{id}/imports/{run}", get(one))
}

#[derive(Deserialize)]
struct JiraStart {
    /// The project's key (`ENG`); it becomes the team's key.
    project: String,
    /// The site (`https://acme.atlassian.net`), with `token`: read through the API.
    #[serde(default)]
    site: Option<String>,
    /// The Atlassian account's email (Jira Cloud); none: `token` is a personal access token.
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    token: Option<String>,
    /// Jira's CSV export, instead of the API.
    #[serde(default)]
    csv: Option<String>,
}

fn row(r: &RunRow) -> J {
    json!({
        "id": r.id,
        "source": r.source,
        "project": r.project,
        "state": r.state,
        "issues": r.issues,
        "report": r.report,
        "created_at": r.created,
        "finished_at": r.finished,
    })
}

struct RunRow {
    id: Uuid,
    source: String,
    project: String,
    state: String,
    issues: i32,
    report: Vec<String>,
    created: i64,
    finished: Option<i64>,
}

async fn forget_stale(st: &AppState) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE import_runs SET state = 'failed', finished_at = now(),
             report = report || ARRAY['The server stopped before the import finished: start it again.']
         WHERE state = 'running' AND created_at < now() - make_interval(mins => $1)",
        STALE_MINUTES
    )
    .execute(&st.pg)
    .await?;
    Ok(())
}

async fn start_jira(
    State(st): State<AppState>,
    a: Authed,
    Path(ws): Path<Uuid>,
    Json(b): Json<JiraStart>,
) -> ApiResult<(StatusCode, Json<J>)> {
    // Admins signed in as themselves: an import adds members.
    allow(&st, &a, ws, true).await?;
    let project = jira::project_key(&b.project).map_err(|e| ApiError::bad(e.to_string()))?;
    enum Read {
        Api(String, Credentials),
        Csv(String),
    }
    let read = match (b.csv, b.site, b.token) {
        (Some(csv), None, None) => Read::Csv(csv),
        (None, Some(site), Some(token)) if !token.trim().is_empty() => {
            let token = connectors::Secret::new(token.trim());
            let credentials = match b.email.map(|e| e.trim().to_string()) {
                Some(email) if !email.is_empty() => {
                    if !email.contains('@') || email.len() > 320 {
                        return Err(ApiError::bad("that is not an email address"));
                    }
                    Credentials::Cloud { email, token }
                }
                _ => Credentials::Bearer(token),
            };
            // Only the site's origin is kept: addresses are built from it.
            let checked = crate::outgoing::address::check(site.trim(), st.cfg.import_allow_private)
                .map_err(ApiError::bad)?;
            let origin = checked.origin().ascii_serialization();
            Read::Api(origin, credentials)
        }
        _ => {
            return Err(ApiError::bad(
                "give the site and a token, or Jira's CSV export",
            ));
        }
    };
    forget_stale(&st).await?;
    let busy = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE state = 'running') AS "running!",
                  count(*) FILTER (WHERE started_by = $1
                                   AND created_at > now() - interval '1 hour') AS "mine!"
           FROM import_runs"#,
        a.account_id
    )
    .fetch_one(&st.pg)
    .await?;
    let (running, mine) = (busy.running, busy.mine);
    if running >= AT_ONCE || mine >= PER_HOUR {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "imports are busy: try again in a moment".into(),
        ));
    }
    let id = Uuid::now_v7();
    let source = match read {
        Read::Api(..) => "jira",
        Read::Csv(_) => "jira_csv",
    };
    let made = sqlx::query!(
        "INSERT INTO import_runs (id, workspace_id, started_by, source, project)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
        id,
        ws,
        a.account_id,
        source,
        project
    )
    .execute(&st.pg)
    .await?;
    if made.rows_affected() == 0 {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "an import of this workspace is running: follow it, then start another".into(),
        ));
    }
    let importer = a.account_id;
    let task_st = st.clone();
    tokio::spawn(async move {
        let st = task_st;
        let limits = Limits::default();
        let bundle = match read {
            Read::Csv(text) => jira::from_csv(&text, &project, limits),
            Read::Api(base, credentials) => {
                match crate::outgoing::send::pinned_client(
                    &base,
                    st.cfg.import_allow_private,
                    TIMEOUT,
                )
                .await
                {
                    Ok((http, _)) => jira::fetch(http, &base, credentials, &project, limits).await,
                    Err(why) => Err(anyhow::anyhow!("{why}")),
                }
            }
        };
        let done = match bundle {
            Ok(mut bundle) => {
                // An admin chose the source: nothing it says may write in an existing member's
                // name, so people never match members by the email it gives.
                for person in &mut bundle.people {
                    person.email = None;
                }
                let issues = bundle.issues.len() as i32;
                match tokio::time::timeout(
                    limits.time,
                    super::apply(&st, ws, importer, &bundle, true),
                )
                .await
                {
                    Ok(Ok(report)) => ("done", issues, report),
                    Ok(Err(e)) => ("failed", issues, vec![format!("Not imported: {e}")]),
                    Err(_) => ("failed", issues, vec!["The import took too long.".into()]),
                }
            }
            Err(e) => ("failed", 0, vec![format!("Not read: {e}")]),
        };
        let (state, issues, report) = done;
        tracing::info!(%ws, run = %id, state, issues, "import finished");
        let saved = sqlx::query!(
            "UPDATE import_runs SET state = $2, issues = $3, report = $4, finished_at = now()
             WHERE id = $1",
            id,
            state,
            issues,
            &report
        )
        .execute(&st.pg)
        .await;
        if let Err(e) = saved {
            tracing::warn!(run = %id, error = %e, "could not record the import's end");
        }
    });
    Ok((StatusCode::ACCEPTED, Json(json!({ "id": id }))))
}

async fn list(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    forget_stale(&st).await?;
    let rows = sqlx::query!(
        r#"SELECT id, source, project, state, issues, report,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM finished_at) * 1000)::bigint AS "finished?"
           FROM import_runs WHERE workspace_id = $1 ORDER BY created_at DESC LIMIT 20"#,
        ws
    )
    .fetch_all(&st.pg)
    .await?;
    let runs: Vec<J> = rows
        .into_iter()
        .map(|r| {
            row(&RunRow {
                id: r.id,
                source: r.source,
                project: r.project,
                state: r.state,
                issues: r.issues,
                report: r.report,
                created: r.created,
                finished: r.finished,
            })
        })
        .collect();
    Ok(Json(json!({ "runs": runs })))
}

async fn one(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, run)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let r = sqlx::query!(
        r#"SELECT id, source, project, state, issues, report,
                  (extract(epoch FROM created_at) * 1000)::bigint AS "created!",
                  (extract(epoch FROM finished_at) * 1000)::bigint AS "finished?"
           FROM import_runs WHERE workspace_id = $1 AND id = $2"#,
        ws,
        run
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(|| ApiError::not_found("no such import"))?;
    Ok(Json(row(&RunRow {
        id: r.id,
        source: r.source,
        project: r.project,
        state: r.state,
        issues: r.issues,
        report: r.report,
        created: r.created,
        finished: r.finished,
    })))
}
