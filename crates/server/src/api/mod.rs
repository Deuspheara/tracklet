//! Public JSON API (used by agents and the MCP server). Every write goes through the same
//! mutation pipeline as the desktop client, so permissions, history and notifications apply.
//!
//! Owns: `routes`, `Ws`, `resolve_ws` and what the files below share. `workspace` and `issues`:
//! the handlers. `view`: what the caller reads. `json`: answers. `resolve`: names to ids.
//! `search`, `changes`, `write`: what the handlers and other modules call.
//! Must not: write any other way than through the mutation pipeline.
use crate::api_doc::ErrorBody;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use model::*;
use protocol::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use sync_server::Store;
use sync_server::transaction as mk_tx;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

mod changes;
pub(crate) mod issues;
mod json;
mod resolve;
mod search;
mod view;
pub(crate) mod workspace;
mod write;

pub use changes::Patch;
pub(crate) use changes::{Change, change_of};
pub use issues::{CommentBody, StateBody};
use issues::{
    add_comment, create_issue, delegated, get_issue, move_state, search_issues, update_issue,
};
pub(crate) use json::{code_links_json, identifier, issue_json};
pub(crate) use resolve::{resolve_issue, resolve_team};
pub use search::SearchQuery;
pub(crate) use search::{IssueFilter, matching};
pub(crate) use view::{View, view, view_as};
use workspace::{labels, me, members, statuses, teams};
pub use write::NewIssue;
pub(crate) use write::{comment_in, create_in, run};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/teams", get(teams))
        .route("/api/v1/labels", get(labels))
        .route("/api/v1/statuses", get(statuses))
        .route("/api/v1/members", get(members))
        .route("/api/v1/issues", get(search_issues).post(create_issue))
        .route("/api/v1/issues/{id}", get(get_issue).patch(update_issue))
        .route("/api/v1/issues/{id}/comments", post(add_comment))
        .route("/api/v1/issues/{id}/state", post(move_state))
        .route("/api/v1/me", get(me))
        .route("/api/v1/me/delegated", get(delegated))
        .merge(crate::attachments::routes())
        .merge(crate::link_previews::routes())
}

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Ws {
    /// The workspace; a token kept to one workspace may leave it out.
    pub workspace: Option<Uuid>,
}

pub(crate) fn resolve_ws(a: &Authed, q: &Ws) -> ApiResult<Uuid> {
    q.workspace
        .or(a.workspace_lock)
        .ok_or_else(|| ApiError::bad("`workspace` is required"))
}

fn now_ms(st: &AppState) -> i64 {
    st.engine.clock.now_ms()
}
