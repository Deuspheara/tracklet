//! The issues a saved view picks for the bulk update (TRK-206): the same ones the view lists in
//! the web app, every condition included, read by the web list's own selection.
//!
//! Owns: `issues_of`. Used by `api_bulk`. Reads only: the writes are the bulk update's.
use crate::api::View;
use crate::api_planning::find;
use crate::{error::*, state::*};
use model::*;
use sync_server::AuthCtx;

/// The issues of the view `name` (its name or id), newest first, as rows of `v`.
pub(crate) async fn issues_of(
    st: &AppState,
    a: &Authed,
    ctx: &AuthCtx,
    v: &View,
    name: &str,
) -> ApiResult<Vec<Row>> {
    let view = find(v, ModelKind::View, "name", name, |_| true)?;
    let ids = crate::web::issues::shown_by_view(
        st,
        a.clone(),
        ctx.workspace_id,
        view.str("filter"),
        view.id_field("team_id"),
    )
    .await?;
    Ok(ids
        .into_iter()
        .filter_map(|id| v.get(ModelKind::Issue, id).cloned())
        .collect())
}
