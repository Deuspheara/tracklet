//! The items of a polling list, shaped as deliveries.
//!
//! Owns: the lists behind `GET /api/v1/triggers/{event}`. Not allowed: routes, or showing more
//! than the caller's own view.
use super::filter::Filter;
use super::subscriptions::Latest;
use crate::api::View;
use crate::error::*;
use crate::state::AppState;
use model::*;
use serde_json::{Value as J, json};
use sync_server::Store;
use uuid::Uuid;

/// Items a polling list answers.
const LATEST: usize = 50;

/// Changes read from the end of the log for the `update` list.
const LOG_WINDOW: i64 = 2_000;

/// The latest `kind` items of `ws` that `q` asks for: changed ones when `updates`, else new ones.
pub(super) async fn items(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    seen: &View,
    ws: Uuid,
    kind: &str,
    q: &Latest,
    updates: bool,
) -> ApiResult<Vec<J>> {
    let filter = Filter::checked(
        seen,
        &[kind.to_string()],
        q.team,
        &[],
        &listed(&q.state),
        &listed(&q.status),
        &listed(&q.changed),
    )?;
    if updates {
        return updated(st, ctx, seen, ws, kind, &filter).await;
    }
    let model = match kind {
        "issue" => ModelKind::Issue,
        "comment" => ModelKind::Comment,
        _ => ModelKind::Project,
    };
    Ok(created(seen, ws, kind, model, &filter))
}

/// Comma separated words of a query value.
fn listed(v: &Option<String>) -> Vec<String> {
    v.as_deref()
        .map(|v| {
            v.split(',')
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The newest items, as `create` deliveries.
fn created(seen: &View, ws: Uuid, kind: &str, model: ModelKind, filter: &Filter) -> Vec<J> {
    let mut rows: Vec<&Row> = seen
        .of(model)
        .filter(|r| {
            r.get("archived_at")
                .is_none_or(|v| matches!(v, Value::Null))
        })
        .filter(|r| {
            filter.allows(
                kind,
                "create",
                &super::events::facts(seen, model, r.id),
                &[],
            )
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse((r.int("created_at"), r.id)));
    rows.into_iter()
        .take(LATEST)
        .filter_map(|r| {
            let data = super::events::data(seen, model, r.id)?;
            Some(json!({
                "id": r.id,
                "version": super::queue::VERSION,
                "event": kind,
                "action": "create",
                "workspace_id": ws,
                "sync_id": null,
                "actor_id": r.id_field("creator_id").or(r.id_field("author_id")),
                "origin": null,
                "created_at": r.int("created_at"),
                "changed": [],
                "data": data,
            }))
        })
        .collect()
}

/// The latest changes of existing items, as `update` deliveries, from the end of the log.
async fn updated(
    st: &AppState,
    ctx: &sync_server::AuthCtx,
    seen: &View,
    ws: Uuid,
    kind: &str,
    filter: &Filter,
) -> ApiResult<Vec<J>> {
    let principal = st.engine.principal(ctx).await?;
    let last = st
        .store
        .last_sync_id(ws)
        .await
        .map_err(ApiError::internal)?;
    let oldest = st
        .store
        .min_retained(ws)
        .await
        .map_err(ApiError::internal)?;
    let after = (last - LOG_WINDOW).max(oldest);
    let actions: Vec<_> = st
        .store
        .actions(ws, after, last, LOG_WINDOW as usize)
        .await
        .map_err(ApiError::internal)?
        .into_iter()
        // What was made in this stretch is told as an update too, if it was changed after: only
        // the making of the item itself is left out. Moving an issue to the trash makes a row too,
        // and is a change of the issue.
        .filter(|a| a.action != protocol::Action::Insert || a.model == ModelKind::IssueTrash)
        .collect();
    let txs: Vec<Uuid> = actions.iter().map(|a| a.tx_id).collect();
    let origins = crate::change_origins::of_transactions(st, ws, &txs).await?;
    // One transaction at a time, so an item changed twice is two items, each saying what that
    // change changed (the delivery queue gets the same from its cursors).
    let mut by_tx: Vec<(Uuid, Vec<protocol::SyncAction>)> = vec![];
    for a in actions {
        match by_tx.iter_mut().find(|(tx, _)| *tx == a.tx_id) {
            Some((_, list)) => list.push(a),
            None => by_tx.push((a.tx_id, vec![a])),
        }
    }
    let wanted = [kind.to_string()];
    let mut trash = None;
    let mut happened: Vec<super::events::Event> = vec![];
    for (_, list) in &by_tx {
        happened.extend(super::events::events_with(
            seen,
            list,
            &principal.groups,
            &wanted,
            &origins,
            &mut trash,
        ));
    }
    happened.retain(|e| e.action == "update" && filter.allows_event(e));
    happened.sort_by_key(|e| std::cmp::Reverse(e.sync_id));
    Ok(happened
        .into_iter()
        .take(LATEST)
        .map(|e| {
            let item = e.data["id"].as_str().unwrap_or_default();
            let id = Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                format!("{ws}/{item}/{}", e.sync_id).as_bytes(),
            );
            super::queue::body(id, ws, &e)
        })
        .collect())
}
