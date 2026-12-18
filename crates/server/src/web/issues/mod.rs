//! Issues: list them, read one, change them.
//!
//! One file per concern: `dto` (what travels), `present` (rows to those types), `list` and
//! `detail` (reads), `create` and `commands` (writes), `comments` (comments and reactions), `relations`,
//! `duplicate`, `move_team` (to another team), `triage`, `history` (recorded changes), `insights` and `progress` (figures), `export` and `import` (CSV files). Which issues a query asks about is
//! `select`; what a list holds and in what order is `filter`, `display`, `group` and `query`
//! (ordering and paging, pure). Handlers stay thin: read the
//! request, call one of these, answer.
//! Owns: the `/api/web/workspaces/{ws}/issues` routes.
mod commands;
mod comments;
mod create;
mod description_versions;
mod detail;
mod display;
pub mod dto;
mod duplicate;
mod export;
mod filter;
mod group;
pub mod history;
mod import;
mod insights;
mod list;
mod move_team;
mod position;
pub mod present;
mod progress;
pub mod query;
mod relations;
mod repeat;
mod select;
mod subscription;
mod triage;

pub(crate) use insights::{InsightParams, admitted, charted};
pub(crate) use select::Selection;
pub(crate) use select::{DAY_MS, ListParams, writers_date};
pub use triage::waiting_counts;
pub(in crate::web) use triage::{Waiting, queued};

/// The issues a saved view shows `auth` in workspace `ws`, exactly as the web list selects them:
/// its `stored` filter, with the display options kept in it, and its `team` if it has one. Newest
/// first. For the bulk update of the public API (TRK-206).
pub async fn shown_by_view(
    st: &AppState,
    auth: crate::state::Authed,
    ws: uuid::Uuid,
    stored: &str,
    team: Option<uuid::Uuid>,
) -> crate::error::ApiResult<Vec<uuid::Uuid>> {
    let ws = super::workspace::Workspace::open(st.clone(), auth, ws).await?;
    let value: serde_json::Value = serde_json::from_str(stored).unwrap_or_default();
    let display = value
        .get("display")
        .filter(|d| d.is_object())
        .map(|d| d.to_string());
    let display = display::Display::parse(display.as_deref());
    let params = select::ListParams {
        team,
        filter: Some(stored.to_string()),
        ..Default::default()
    };
    let mut shown: Vec<&model::Row> = select::select(&ws, &params, &display, &[])?
        .issues
        .into_iter()
        .map(|s| s.row)
        .collect();
    shown.sort_by(|a, b| {
        b.int("created_at")
            .cmp(&a.int("created_at"))
            .then(b.int("number").cmp(&a.int("number")))
    });
    Ok(shown.into_iter().map(|r| r.id).collect())
}

use crate::state::AppState;
use axum::extract::DefaultBodyLimit;
use utoipa_axum::{
    router::{OpenApiRouter, UtoipaMethodRouterExt},
    routes,
};

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list::list_issues, create::create_issue))
        .routes(routes!(
            detail::get_issue,
            commands::update_issue,
            commands::trash_issue
        ))
        .routes(routes!(description_versions::get_description_version))
        .routes(routes!(commands::restore_issue))
        .routes(routes!(commands::save_description))
        .routes(routes!(comments::add_comment))
        .routes(routes!(comments::edit_comment, comments::delete_comment))
        .routes(routes!(duplicate::duplicate_issue))
        .routes(routes!(move_team::move_issue))
        .routes(routes!(position::place_sub_issue))
        .routes(routes!(position::rank_issue))
        .routes(routes!(repeat::repeat_issue))
        .routes(routes!(relations::add_relation))
        .routes(routes!(relations::remove_relation))
        .routes(routes!(triage::list_triage))
        .routes(routes!(triage::triage_issue))
        .routes(routes!(insights::insights))
        .routes(routes!(progress::progress))
        .routes(routes!(export::export_issues))
        // A file of rows is larger than other requests.
        .routes(routes!(import::import_issues).layer(DefaultBodyLimit::max(import::BODY_MAX)))
        .routes(routes!(comments::toggle_reaction))
}
