//! Public JSON API for planning rows: projects and labels (and, in `milestones` and
//! `initiatives`, those), plus the name-or-id lookups issue writes use for them. Entry points: `routes`,
//! `resolve_project`, `resolve_labels`, `milestone_op`.
pub(crate) mod initiatives;
pub(crate) mod milestones;

use crate::api::{View, Ws, resolve_team, resolve_ws, run, view};
use crate::api_doc::ErrorBody;
use crate::api_planning::format_day;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Query, State},
    routing::{get, post},
};
use model::*;
use protocol::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use utoipa::ToSchema;
use uuid::Uuid;

/// `Project.state` values by API name (the same numbers the desktop shows).
pub(crate) const STATUSES: [(&str, i64); 5] = [
    ("backlog", 4),
    ("planned", 0),
    ("in_progress", 1),
    ("completed", 2),
    ("canceled", 3),
];
const DEFAULT_COLOR: &str = "#5b6ee1";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/projects", get(projects).post(create_project))
        .route("/api/v1/labels/new", post(create_label))
        .merge(initiatives::routes())
        .merge(milestones::routes())
}

pub(crate) fn resolve_project(v: &View, name_or_id: &str) -> ApiResult<Uuid> {
    let id = Uuid::parse_str(name_or_id).ok();
    v.of(ModelKind::Project)
        .find(|p| Some(p.id) == id || p.str("name").eq_ignore_ascii_case(name_or_id))
        .map(|p| p.id)
        .ok_or_else(|| ApiError::bad(format!("unknown project: {name_or_id}")))
}

/// Label ids for names or ids, restricted to workspace labels and labels of `team`.
pub(crate) fn resolve_labels(v: &View, team: Uuid, wanted: &[String]) -> ApiResult<Vec<Uuid>> {
    wanted
        .iter()
        .map(|w| {
            let id = Uuid::parse_str(w).ok();
            v.of(ModelKind::Label)
                .filter(|l| l.id_field("team_id").is_none_or(|t| t == team))
                .find(|l| Some(l.id) == id || l.str("name").eq_ignore_ascii_case(w))
                .map(|l| l.id)
                .ok_or_else(|| ApiError::bad(format!("unknown label: {w}")))
        })
        .collect()
}

/// The write that puts `issue` (of `team`) in a milestone of `project`, or clears it for `"none"`.
pub(crate) fn milestone_op(
    v: &View,
    issue: Uuid,
    team: Uuid,
    project: Option<Uuid>,
    wanted: &str,
) -> ApiResult<Op> {
    let milestone = if wanted.eq_ignore_ascii_case("none") {
        None
    } else {
        let id = Uuid::parse_str(wanted).ok();
        let found = v
            .of(ModelKind::Milestone)
            .filter(|m| project.is_some() && m.id_field("project_id") == project)
            .find(|m| Some(m.id) == id || m.str("name").eq_ignore_ascii_case(wanted));
        let m = found.ok_or_else(|| {
            ApiError::bad(format!("no milestone {wanted} in the issue's project"))
        })?;
        Some(m.id)
    };
    let id = issue_milestone_id(issue);
    Ok(match v.get(ModelKind::IssueMilestone, id) {
        Some(_) => Op::Update {
            model: ModelKind::IssueMilestone,
            id,
            fields: [(
                "milestone_id".to_string(),
                milestone.map_or(Value::Null, Value::Id),
            )]
            .into_iter()
            .collect(),
        },
        None => Op::Insert {
            model: ModelKind::IssueMilestone,
            id,
            fields: IssueMilestone {
                id,
                team_id: team,
                issue_id: issue,
                milestone_id: milestone,
            }
            .to_fields(),
        },
    })
}

pub(crate) fn status_name(state: i64) -> &'static str {
    STATUSES
        .iter()
        .find(|s| s.1 == state)
        .map_or("backlog", |s| s.0)
}

pub(crate) fn valid_name(name: &str) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::bad("name must be 1..120 characters"));
    }
    Ok(name.to_string())
}

/// The `Project.state` of an API status name.
pub(crate) fn status_value(name: &str) -> Option<i64> {
    STATUSES.iter().find(|s| s.0 == name).map(|s| s.1)
}

pub(crate) fn project_json(v: &View, p: &Row) -> J {
    let issues: Vec<&Row> = v
        .of(ModelKind::Issue)
        .filter(|i| i.id_field("project_id") == Some(p.id))
        .filter(|i| matches!(i.get("archived_at"), Some(Value::Null) | None))
        .collect();
    let done = issues
        .iter()
        .filter(|i| {
            i.id_field("state_id")
                .and_then(|s| v.get(ModelKind::WorkflowState, s))
                .is_some_and(|s| s.int("kind") == STATE_DONE)
        })
        .count();
    let mut milestones: Vec<&Row> = v
        .of(ModelKind::Milestone)
        .filter(|m| m.id_field("project_id") == Some(p.id))
        .collect();
    milestones.sort_by_key(|m| (m.str("sort_key"), m.id));
    let milestones: Vec<J> = milestones
        .into_iter()
        .map(milestones::milestone_json)
        .collect();
    let day = |field: &str| p.get(field).and_then(Value::as_int).map(format_day);
    let lead = p
        .id_field("lead_id")
        .and_then(|l| v.get(ModelKind::User, l));
    json!({
        "id": p.id,
        "name": p.str("name"),
        "summary": p.str("summary"),
        "status": status_name(p.int("state")),
        "lead": lead.map(|l| l.str("name")),
        "start_date": day("start_date"),
        "target_date": day("target_date"),
        "milestones": milestones,
        "issues": issues.len(),
        "done": done,
        "icon": icon_name(v, p.id),
    })
}

/// The Phosphor icon a project shows: its chosen one, else the default of its id.
pub(crate) fn icon_name(v: &View, project: Uuid) -> String {
    match v.get(ModelKind::ProjectIcon, project_icon_id(project)) {
        Some(r) => r.str("icon").to_string(),
        None => default_project_icon(project).to_string(),
    }
}

/// The write that makes `icon` the project's: an update when a choice exists, else an insert.
pub(crate) fn icon_op(v: &View, project: Uuid, icon: &str) -> ApiResult<Op> {
    if !PROJECT_ICONS.contains(&icon) {
        return Err(ApiError::bad("unknown project icon"));
    }
    let id = project_icon_id(project);
    let row = ProjectIcon {
        id,
        project_id: project,
        icon: icon.to_string(),
    };
    Ok(if v.get(ModelKind::ProjectIcon, id).is_some() {
        Op::Update {
            model: ModelKind::ProjectIcon,
            id,
            fields: [("icon".to_string(), Value::Str(icon.to_string()))].into(),
        }
    } else {
        Op::Insert {
            model: ModelKind::ProjectIcon,
            id,
            fields: row.to_fields(),
        }
    })
}

#[utoipa::path(
    get, path = "/api/v1/projects", operation_id = "listProjects", tag = "projects",
    params(Ws),
    responses((status = 200, description = "`projects` that are not archived, with their milestones, issue counts and `icon` (a Phosphor icon name: the chosen one, else the default of the id).", body = Object),
        (status = 400, description = "A missing workspace or a value not understood.", body = ErrorBody))
)]
async fn projects(
    State(st): State<AppState>,
    a: Authed,
    Query(q): Query<Ws>,
) -> ApiResult<Json<J>> {
    let ctx = st.ctx_for(&a, resolve_ws(&a, &q)?).await?;
    let v = view(&st, &ctx).await?;
    let out: Vec<J> = v
        .of(ModelKind::Project)
        .filter(|p| matches!(p.get("archived_at"), Some(Value::Null) | None))
        .map(|p| project_json(&v, p))
        .collect();
    Ok(Json(json!({ "projects": out })))
}

#[derive(Deserialize, ToSchema)]
struct NewProject {
    workspace: Option<Uuid>,
    name: String,
    #[serde(default)]
    summary: String,
    /// `backlog`, `planned`, `in_progress`, `completed` or `canceled` (`STATUSES`); planned
    /// when omitted.
    status: Option<String>,
    color: Option<String>,
    /// A Phosphor icon name from `PROJECT_ICONS` (`device-mobile`, `bug`, `rocket-launch`,
    /// `globe`, `palette`, `hard-drives`, `lightbulb`, `image`, `lock`, `chat-circle`,
    /// `megaphone`, `star`); one is picked from the id when omitted.
    icon: Option<String>,
    /// Team key or id the project belongs to.
    team: Option<String>,
}

#[utoipa::path(
    post, path = "/api/v1/projects", operation_id = "createProject", tag = "projects",
    request_body = NewProject,
    responses((status = 200, description = "The new project.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 404, description = "No such team.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create_project(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewProject>,
) -> ApiResult<Json<J>> {
    let ws = Ws {
        workspace: b.workspace,
    };
    let ctx = st.ctx_for(&a, resolve_ws(&a, &ws)?).await?;
    let v = view(&st, &ctx).await?;
    let wanted = b.status.as_deref().unwrap_or("planned");
    let state = STATUSES
        .iter()
        .find(|s| s.0 == wanted)
        .map(|s| s.1)
        .ok_or_else(|| ApiError::bad("unknown project status"))?;
    let team = match &b.team {
        Some(t) => Some(resolve_team(&v, t).ok_or_else(|| ApiError::not_found("team not found"))?),
        None => None,
    };
    let id = Uuid::now_v7();
    let project = Project {
        id,
        name: valid_name(&b.name)?,
        summary: b.summary.chars().take(2000).collect(),
        state,
        lead_id: None,
        start_date: None,
        target_date: None,
        color: b.color.unwrap_or_else(|| DEFAULT_COLOR.to_string()),
        archived_at: None,
    };
    let mut ops = vec![Op::Insert {
        model: ModelKind::Project,
        id,
        fields: project.to_fields(),
    }];
    if let Some(team_id) = team {
        let link = Uuid::now_v7();
        ops.push(Op::Insert {
            model: ModelKind::ProjectTeam,
            id: link,
            fields: ProjectTeam {
                id: link,
                project_id: id,
                team_id,
            }
            .to_fields(),
        });
    }
    if let Some(icon) = &b.icon {
        ops.push(icon_op(&v, id, icon)?);
    }
    run(&st, &ctx, ops).await?;
    let v = view(&st, &ctx).await?;
    let p = v
        .get(ModelKind::Project, id)
        .ok_or_else(|| ApiError::internal("created project not visible"))?;
    Ok(Json(project_json(&v, p)))
}

#[derive(Deserialize, ToSchema)]
struct NewLabel {
    workspace: Option<Uuid>,
    name: String,
    color: Option<String>,
}

#[utoipa::path(
    post, path = "/api/v1/labels/new", operation_id = "createLabel", tag = "workspace",
    request_body = NewLabel,
    responses((status = 200, description = "The new label.", body = Object),
        (status = 400, description = "A missing workspace, malformed JSON or a value not understood.", body = ErrorBody),
        (status = 422, description = "The body does not match the schema, or the change was refused.", body = ErrorBody))
)]
async fn create_label(
    State(st): State<AppState>,
    a: Authed,
    Json(b): Json<NewLabel>,
) -> ApiResult<Json<J>> {
    let ws = Ws {
        workspace: b.workspace,
    };
    let ctx = st.ctx_for(&a, resolve_ws(&a, &ws)?).await?;
    let id = Uuid::now_v7();
    let label = Label {
        id,
        team_id: None,
        name: valid_name(&b.name)?,
        color: b.color.unwrap_or_else(|| DEFAULT_COLOR.to_string()),
    };
    run(
        &st,
        &ctx,
        vec![Op::Insert {
            model: ModelKind::Label,
            id,
            fields: label.to_fields(),
        }],
    )
    .await?;
    Ok(Json(json!({ "id": id })))
}
