//! What happened lately on the issues you made or have.
//!
//! Owns: `GET /api/web/workspaces/{ws}/activity`.
use super::common::ErrorBody;
use super::issues::dto::{Activity, IssueLink};
use super::issues::history;
use super::issues::present::{self, is_live};
use super::rich;
use super::workspace::Workspace;
use crate::state::AppState;
use axum::Json;
use model::*;
use serde::Serialize;
use std::collections::HashMap;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Most events listed.
const LISTED: usize = 100;
/// Longest preview of a comment, in characters.
const PREVIEW: usize = 160;

#[derive(Serialize, ToSchema)]
pub struct Event {
    /// The comment's or the change's id.
    pub id: Uuid,
    pub at: i64,
    pub actor_id: Uuid,
    pub issue: IssueLink,
    /// The change; absent for a comment.
    pub change: Option<Activity>,
    /// The comment's first words.
    pub comment: Option<String>,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(my_activity))
}

/// Changes and comments on your issues, newest first.
#[utoipa::path(get, path = "/workspaces/{ws}/activity", operation_id = "getActivity",
    params(("ws" = Uuid, Path)),
    responses((status = 200, body = Vec<Event>), (status = 401, body = ErrorBody)))]
async fn my_activity(ws: Workspace) -> Json<Vec<Event>> {
    let me = Some(ws.user_id());
    let mine: HashMap<Uuid, &Row> = ws
        .rows(ModelKind::Issue)
        .filter(|i| {
            is_live(i) && (i.id_field("assignee_id") == me || i.id_field("creator_id") == me)
        })
        .map(|i| (i.id, i))
        .collect();
    let on = |row: &Row| {
        row.id_field("issue_id")
            .and_then(|id| mine.get(&id).copied())
    };
    // Newest first, cut before the costly part: naming what changed.
    let mut found: Vec<(i64, &Row, &Row)> = [ModelKind::IssueHistory, ModelKind::Comment]
        .into_iter()
        .flat_map(|model| ws.rows(model))
        // What GitHub did is told on the issue; the statuses it moved are listed here.
        .filter(|r| r.str("field") != GIT_HISTORY_FIELD && r.str("field") != EXTERNAL_HISTORY_FIELD)
        // A comment by someone blocked is not worth a line saying it is hidden.
        .filter(|r| !(r.model == ModelKind::Comment && ws.hides(r.model, r.id)))
        .filter_map(|r| Some((r.int("created_at"), r, on(r)?)))
        .collect();
    found.sort_by_key(|(at, r, _)| std::cmp::Reverse((*at, r.id)));
    let events = found
        .into_iter()
        .take(LISTED)
        .map(|(at, row, issue)| {
            let comment = (row.model == ModelKind::Comment).then(|| {
                let text = rich::read(present::stored(row, "body"))
                    .iter()
                    .flat_map(|line| &line.spans)
                    .map(|span| span.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                text.chars().take(PREVIEW).collect::<String>()
            });
            let change = comment.is_none().then(|| history::entry(&ws, row));
            Event {
                id: row.id,
                at,
                actor_id: row
                    .id_field(if comment.is_some() {
                        "author_id"
                    } else {
                        "actor_id"
                    })
                    .unwrap_or_default(),
                issue: present::link(&ws, issue),
                change,
                comment,
            }
        })
        .collect();
    Json(events)
}
