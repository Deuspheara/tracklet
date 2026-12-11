//! The directory: what every screen needs to name things (teams and their statuses, people,
//! labels, projects, cycles). Small, and changes rarely.
//!
//! Owns: `GET /api/web/workspaces/{ws}/directory`.
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::state::AppState;
use axum::Json;
use model::*;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct Directory {
    pub workspace_id: Uuid,
    pub name: String,
    pub me: Me,
    pub teams: Vec<DirectoryTeam>,
    pub users: Vec<Person>,
    pub labels: Vec<DirectoryLabel>,
    pub projects: Vec<ProjectRef>,
    pub cycles: Vec<DirectoryCycle>,
}

#[derive(Serialize, ToSchema)]
pub struct Me {
    pub user_id: Uuid,
    /// 0 guest, 1 member, 2 admin, 3 owner.
    pub role: i64,
}

#[derive(Serialize, ToSchema)]
pub struct DirectoryTeam {
    pub id: Uuid,
    pub key: String,
    pub name: String,
    /// The colour chosen for the team, when one was.
    pub color: Option<String>,
    /// In workflow order.
    pub states: Vec<WorkflowStatus>,
    pub member_ids: Vec<Uuid>,
    /// How its estimates read: 0 Fibonacci, 1 linear, 2 T-shirt sizes.
    pub estimate_scale: i64,
}

#[derive(Serialize, ToSchema)]
pub struct WorkflowStatus {
    pub id: Uuid,
    pub name: String,
    /// 0 backlog, 1 todo, 2 started, 3 done, 4 canceled.
    pub kind: i64,
    pub color: String,
}

#[derive(Serialize, ToSchema)]
pub struct Person {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub color: String,
    /// The companion they wear; the default for their id when they chose none.
    pub avatar: Avatar,
    pub is_agent: bool,
    /// You blocked this person: what they write is hidden from you.
    pub blocked: bool,
    /// Workspace role; absent for someone who left.
    pub role: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct DirectoryLabel {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    /// Absent for a label of the whole workspace.
    pub team_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct ProjectRef {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    /// A Phosphor icon name; the default for the id when none was chosen.
    pub icon: String,
}

/// How a person is drawn: a character, a face, and their colour.
#[derive(Serialize, ToSchema)]
pub struct Avatar {
    /// One of `cat`, `blob`, `peach`, `sprout`, `robot`, `ghost`.
    pub character: String,
    /// One of `wink`, `smile`, `happy`, `owl`, `visor`, `wow`.
    pub face: String,
    pub color: String,
}

/// What a person wears: their chosen row, else the default of their id (agents: a robot).
pub fn avatar_of(ws: &Workspace, user: &Row) -> Avatar {
    let chosen = ws.row(ModelKind::UserAvatar, user_avatar_id(user.id));
    let (character, face) = match chosen {
        Some(r) => (r.str("character").to_string(), r.str("face").to_string()),
        None => {
            let (c, f) = default_avatar(user.id, user.int("kind") == USER_AGENT);
            (c.to_string(), f.to_string())
        }
    };
    Avatar {
        character,
        face,
        color: user.str("color").to_string(),
    }
}

/// The icon of a project: its chosen row, else the default of its id.
pub fn icon_of(ws: &Workspace, project: Uuid) -> String {
    match ws.row(ModelKind::ProjectIcon, project_icon_id(project)) {
        Some(r) => r.str("icon").to_string(),
        None => default_project_icon(project).to_string(),
    }
}

#[derive(Serialize, ToSchema)]
pub struct DirectoryCycle {
    pub id: Uuid,
    pub team_id: Uuid,
    pub number: i64,
    pub name: String,
    /// Days since 1970-01-01.
    pub starts_on: i64,
    pub ends_on: i64,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(directory))
}

/// Everything the app needs to name teams, statuses, people, labels, projects and cycles.
#[utoipa::path(get, path = "/workspaces/{ws}/directory", operation_id = "getDirectory",
    params(("ws" = Uuid, Path)),
    responses((status = 200, body = Directory), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn directory(ws: Workspace) -> Json<Directory> {
    Json(Directory {
        workspace_id: ws.id(),
        name: ws
            .rows(ModelKind::Workspace)
            .next()
            .map(|w| w.str("name").to_string())
            .unwrap_or_default(),
        me: Me {
            user_id: ws.user_id(),
            role: ws.role(),
        },
        teams: teams(&ws),
        users: people(&ws),
        labels: labels(&ws),
        projects: projects(&ws),
        cycles: cycles(&ws),
    })
}

fn teams(ws: &Workspace) -> Vec<DirectoryTeam> {
    let mut teams: Vec<DirectoryTeam> = ws
        .rows(ModelKind::Team)
        .map(|team| DirectoryTeam {
            id: team.id,
            key: team.str("key").to_string(),
            name: team.str("name").to_string(),
            color: ws
                .row(ModelKind::TeamProfile, team_profile_id(team.id))
                .map(|p| p.str("color").to_string())
                .filter(|c| !c.is_empty()),
            states: states(ws, team.id),
            member_ids: ws
                .rows_of(ModelKind::Membership, "team_id", team.id)
                .filter_map(|m| m.id_field("user_id"))
                .collect(),
            estimate_scale: ws
                .row(ModelKind::TeamEstimate, team_estimate_id(team.id))
                .map_or(0, |e| e.int("scale")),
        })
        .collect();
    teams.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    teams
}

fn states(ws: &Workspace, team: Uuid) -> Vec<WorkflowStatus> {
    let mut rows: Vec<&Row> = ws
        .rows_of(ModelKind::WorkflowState, "team_id", team)
        .collect();
    // The picker lists statuses the way work moves: backlog first, canceled last.
    rows.sort_by(|a, b| {
        a.int("kind")
            .cmp(&b.int("kind"))
            .then_with(|| a.str("position").cmp(b.str("position")))
    });
    rows.into_iter()
        .map(|s| WorkflowStatus {
            id: s.id,
            name: s.str("name").to_string(),
            kind: s.int("kind"),
            color: s.str("color").to_string(),
        })
        .collect()
}

fn people(ws: &Workspace) -> Vec<Person> {
    let mut people: Vec<Person> = ws
        .rows(ModelKind::User)
        .map(|u| Person {
            id: u.id,
            name: u.str("name").to_string(),
            email: u.str("email").to_string(),
            color: u.str("color").to_string(),
            avatar: avatar_of(ws, u),
            is_agent: u.int("kind") == USER_AGENT,
            blocked: ws
                .row(ModelKind::UserBlock, user_block_id(ws.user_id(), u.id))
                .is_some(),
            role: ws
                .rows_of(ModelKind::Membership, "user_id", u.id)
                .filter(|m| m.id_field("team_id").is_none())
                .map(|m| m.int("role"))
                .max(),
        })
        .collect();
    people.sort_by_cached_key(|p| (p.name.to_lowercase(), p.id));
    people
}

fn labels(ws: &Workspace) -> Vec<DirectoryLabel> {
    let mut labels: Vec<DirectoryLabel> = ws
        .rows(ModelKind::Label)
        .map(|l| DirectoryLabel {
            id: l.id,
            name: l.str("name").to_string(),
            color: l.str("color").to_string(),
            team_id: l.id_field("team_id"),
        })
        .collect();
    labels.sort_by_cached_key(|l| (l.name.to_lowercase(), l.id));
    labels
}

fn projects(ws: &Workspace) -> Vec<ProjectRef> {
    let mut projects: Vec<ProjectRef> = ws
        .rows(ModelKind::Project)
        .filter(|p| p.get("archived_at").is_none_or(Value::is_null))
        .map(|p| ProjectRef {
            id: p.id,
            name: p.str("name").to_string(),
            color: p.str("color").to_string(),
            icon: icon_of(ws, p.id),
        })
        .collect();
    projects.sort_by_cached_key(|p| (p.name.to_lowercase(), p.id));
    projects
}

fn cycles(ws: &Workspace) -> Vec<DirectoryCycle> {
    let mut cycles: Vec<DirectoryCycle> = ws
        .rows(ModelKind::Cycle)
        .filter(|c| {
            ws.row(ModelKind::CycleArchive, cycle_archive_id(c.id))
                .is_none()
        })
        .map(|c| DirectoryCycle {
            id: c.id,
            team_id: c.id_field("team_id").unwrap_or_default(),
            number: c.int("number"),
            name: c.str("name").to_string(),
            starts_on: c.int("starts_at"),
            ends_on: c.int("ends_at"),
        })
        .collect();
    cycles.sort_by_key(|c| (c.team_id, c.number));
    cycles
}
