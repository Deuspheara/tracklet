//! What one caller may read of a workspace, as rows.
//!
//! Owns: `View`, `view`, `view_as`.
//! Must not: give rows the caller may not read, except to a system context in `view_as`.
use super::*;
use crate::web::{Entry, Key, Snapshot};
use std::sync::{Arc, OnceLock};

/// The rows come from the server's copy of the workspace: a request reads from the database only
/// what changed since the last one.
pub(crate) struct View {
    snapshot: Arc<Snapshot>,
    groups: Vec<Uuid>,
    /// The readable rows of each kind asked for so far, oldest first.
    listed: Vec<OnceLock<Vec<Arc<Entry>>>>,
}
impl View {
    async fn open(st: &AppState, ws: Uuid, groups: Option<Vec<Uuid>>) -> ApiResult<View> {
        let snapshot = st.web.current(&st.store, ws).await?;
        // No groups given: every team's and the workspace's.
        let groups = groups.unwrap_or_else(|| {
            let teams = snapshot.shared(ModelKind::Team).map(|e| e.row.id);
            teams.chain([ws]).collect()
        });
        Ok(View {
            snapshot,
            groups,
            listed: ModelKind::ALL.iter().map(|_| OnceLock::new()).collect(),
        })
    }

    fn readable(&self, row: &Row) -> bool {
        row.groups.iter().any(|g| self.groups.contains(g))
    }

    /// Oldest first.
    pub(crate) fn of(&self, m: ModelKind) -> impl Iterator<Item = &Row> {
        let rows = self.listed[m as usize].get_or_init(|| {
            let all = self.snapshot.shared(m);
            let mut rows: Vec<_> = all.filter(|e| self.readable(&e.row)).cloned().collect();
            rows.sort_by_cached_key(|e| (e.row.int("created_at"), e.row.id));
            rows
        });
        rows.iter().map(|e| &e.row)
    }

    /// For a reader that only picks or counts: skips putting every row of the kind in order.
    pub(crate) fn unordered(&self, m: ModelKind) -> impl Iterator<Item = &Row> {
        let rows = self.snapshot.shared(m).map(|e| &e.row);
        rows.filter(|r| self.readable(r))
    }

    /// The rows of `m` whose `field` points at `id`, oldest first, looked up rather than searched
    /// for.
    pub(crate) fn referring(&self, m: ModelKind, field: &'static str, id: Uuid) -> Vec<&Row> {
        let found = self
            .snapshot
            .matching(m, field, Key::Id(id))
            .map(|e| &e.row);
        let mut rows: Vec<&Row> = found.filter(|r| self.readable(r)).collect();
        rows.sort_by_cached_key(|r| (r.int("created_at"), r.id));
        rows
    }

    /// The plain text of a description or comment body, lower case, decoded once per version.
    pub(crate) fn plain_text(&self, row: &Row) -> &str {
        let entry = self.snapshot.entry(row.model, row.id);
        entry.map_or("", |e| e.plain_text())
    }

    pub(crate) fn get(&self, m: ModelKind, id: Uuid) -> Option<&Row> {
        let row = &self.snapshot.entry(m, id)?.row;
        self.readable(row).then_some(row)
    }
}

pub(crate) async fn view(st: &AppState, ctx: &sync_server::AuthCtx) -> ApiResult<View> {
    if !ctx.system {
        let read = sync_server::Scope::Read;
        crate::authz::require_scope(ctx.scopes, read, "token lacks read scope")?;
    }
    let p = st.engine.principal(ctx).await?;
    View::open(st, ctx.workspace_id, Some(p.groups.into_iter().collect())).await
}

/// Everything `ctx` may read in its workspace; for a system context (a connector's actor, which
/// is no member), every team's.
pub(crate) async fn view_as(st: &AppState, ctx: &sync_server::AuthCtx) -> ApiResult<View> {
    if !ctx.system {
        return view(st, ctx).await;
    }
    View::open(st, ctx.workspace_id, None).await
}
