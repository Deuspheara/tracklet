//! What one caller may read of a workspace, as rows.
//!
//! Owns: `View`, `view`, `view_as`.
//! Must not: give rows the caller may not read, except to a system context in `view_as`.
use super::*;

pub(crate) struct View {
    rows: Vec<Row>,
}
impl View {
    pub(crate) fn of(&self, m: ModelKind) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.model == m)
    }
    pub(crate) fn get(&self, m: ModelKind, id: Uuid) -> Option<&Row> {
        self.of(m).find(|r| r.id == id)
    }
}

pub(crate) async fn view(st: &AppState, ctx: &sync_server::AuthCtx) -> ApiResult<View> {
    if !ctx.system && !ctx.scopes.has(sync_server::Scope::Read) {
        return Err(ApiError::forbidden("token lacks read scope"));
    }
    let p = st.engine.principal(ctx).await?;
    let (_, rows) = st.store.snapshot(ctx.workspace_id, &p.groups).await?;
    Ok(View { rows })
}

/// Everything `ctx` may read in its workspace; for a system context (a connector's actor, which
/// is no member), every team's.
pub(crate) async fn view_as(st: &AppState, ctx: &sync_server::AuthCtx) -> ApiResult<View> {
    if !ctx.system {
        return view(st, ctx).await;
    }
    let mut groups: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM entities WHERE workspace_id = $1 AND model = 'team'")
            .bind(ctx.workspace_id)
            .fetch_all(&st.pg)
            .await?;
    groups.push(ctx.workspace_id);
    let (_, rows) = st.store.snapshot(ctx.workspace_id, &groups).await?;
    Ok(View { rows })
}
