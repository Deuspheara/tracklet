//! Imports started from the apps (ADR 0031): an admin signed in as themselves starts a Jira import
//! (its API with a token, or its CSV export), then follows it. A run is a task of this server, not
//! a workflow, so the token never leaves its memory; `import_runs` keeps who, when, how it went
//! and the report, never the token. One run at a time per workspace, two on the server.
//!
//! Owns: `POST /workspaces/{id}/imports/jira`, `GET /workspaces/{id}/imports`,
//! `GET /workspaces/{id}/imports/{run}`. Tables: `import_runs`.
//! Not allowed: storing, logging or answering with a credential; calling an address that did not
//! pass the private-address check.
mod store;
mod task;

use super::jira;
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
use uuid::Uuid;

/// Largest request: an export of a few thousand issues.
const BODY_MAX: usize = 24 << 20;
/// Runs on this server at once.
const AT_ONCE: i64 = 2;
/// Runs one person may start in an hour.
const PER_HOUR: i64 = 10;
/// A run still marked running after this long was cut short by a stopped server.
const STALE_MINUTES: i32 = 60;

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

fn row(r: &store::Run) -> J {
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

async fn forget_stale(st: &AppState) -> sqlx::Result<()> {
    store::fail_stale(&st.pg, STALE_MINUTES).await
}

/// Refuse a new run while the server or the person has had enough.
async fn has_room(st: &AppState, account: Uuid) -> ApiResult<()> {
    let (running, mine) = store::load(&st.pg, account).await?;
    if running >= AT_ONCE || mine >= PER_HOUR {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "imports are busy: try again in a moment".into(),
        ));
    }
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
    let read = task::source(b, st.cfg.import_allow_private)?;
    forget_stale(&st).await?;
    has_room(&st, a.account_id).await?;
    let id = Uuid::now_v7();
    let new = store::New {
        id,
        workspace: ws,
        by: a.account_id,
        source: read.source(),
        project: &project,
    };
    if !store::start(&st.pg, new).await? {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "an import of this workspace is running: follow it, then start another".into(),
        ));
    }
    let job = task::Job {
        id,
        workspace: ws,
        importer: a.account_id,
        project,
        read,
    };
    tokio::spawn(task::run(st.clone(), job));
    Ok((StatusCode::ACCEPTED, Json(json!({ "id": id }))))
}

async fn list(State(st): State<AppState>, a: Authed, Path(ws): Path<Uuid>) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    forget_stale(&st).await?;
    let rows = store::latest(&st.pg, ws).await?;
    let runs: Vec<J> = rows.iter().map(row).collect();
    Ok(Json(json!({ "runs": runs })))
}

async fn one(
    State(st): State<AppState>,
    a: Authed,
    Path((ws, run)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<J>> {
    allow(&st, &a, ws, false).await?;
    let r = store::one(&st.pg, ws, run)
        .await?
        .ok_or_else(|| ApiError::not_found("no such import"))?;
    Ok(Json(row(&r)))
}
