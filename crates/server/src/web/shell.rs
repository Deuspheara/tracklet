//! What the app's frame shows beside every screen, in one answer: how much of the inbox is
//! unread, how much waits in each triage queue, how many drafts are kept and which saved views
//! there are.
//!
//! Counting is left to the features that list these things, so a count and its list agree.
//! Owns: `GET /api/web/workspaces/{ws}/shell`. Depends on: `inbox`, `issues` (counts).
use super::common::ErrorBody;
use super::workspace::Workspace;
use super::{inbox, issues};
use crate::state::AppState;
use axum::Json;
use model::*;
use serde::Serialize;
use std::collections::BTreeMap;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// A saved view, as far as a list of them needs it.
#[derive(Serialize, ToSchema)]
pub struct ShellView {
    pub id: Uuid,
    pub name: String,
    /// Whether others see it: the whole workspace, or the team it names.
    pub shared: bool,
    pub team_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Shell {
    /// Unread notifications in the inbox, those snoozed aside.
    pub unread: usize,
    /// The teams with triage on, each with how many issues wait in its queue.
    pub triage: BTreeMap<Uuid, usize>,
    /// The drafts you keep.
    pub drafts: usize,
    /// The saved views you can see.
    pub views: Vec<ShellView>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(shell))
}

/// The counts and names the frame of the app shows.
#[utoipa::path(get, path = "/workspaces/{ws}/shell", operation_id = "getShell",
    params(("ws" = Uuid, Path)),
    responses((status = 200, body = Shell), (status = 401, body = ErrorBody)))]
async fn shell(ws: Workspace) -> Json<Shell> {
    let views = ws
        .rows(ModelKind::View)
        .map(|v| ShellView {
            id: v.id,
            name: v.str("name").to_string(),
            shared: v.get("shared") == Some(&Value::Bool(true)),
            team_id: v.id_field("team_id"),
        })
        .collect();
    Json(Shell {
        unread: inbox::unread_count(&ws),
        triage: issues::waiting_counts(&ws),
        drafts: ws
            .rows_of(ModelKind::SavedDraft, "user_id", ws.user_id())
            .count(),
        views,
    })
}
