//! Reading the change log into deliveries. Each webhook has its own cursor, moved in the same
//! transaction that stores its deliveries, so a change is queued once even with several
//! replicas looking.
//!
//! Owns: `collect`. Tables: `webhooks`, `webhook_deliveries`.
use super::events::events;
use crate::api::view;
use crate::state::AppState;
use model::ROLE_ADMIN;
use serde_json::json;
use sqlx::Row as _;
use sync_server::{AuthCtx, Scopes, Store};
use uuid::Uuid;

/// Changes read for one webhook in one go.
const PAGE: usize = 500;

/// The groups `user` reads while they administer `ws`; `None` once they do not.
pub(super) async fn admin_groups(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
) -> anyhow::Result<Option<(AuthCtx, Vec<Uuid>)>> {
    let ctx = AuthCtx {
        user_id: user,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    let p = st.engine.principal(&ctx).await?;
    let admin = p.role.is_some_and(|r| r >= ROLE_ADMIN);
    Ok(admin.then_some((ctx, p.groups)))
}

pub(super) async fn collect(st: &AppState, ws: Uuid, now_ms: i64) -> anyhow::Result<usize> {
    let hooks = sqlx::query(
        "SELECT id, events, created_by, cursor FROM webhooks
         WHERE workspace_id = $1 AND enabled",
    )
    .bind(ws)
    .fetch_all(&st.pg)
    .await?;
    if hooks.is_empty() {
        return Ok(0);
    }
    let last = st.store.last_sync_id(ws).await?;
    let oldest = st.store.min_retained(ws).await?;
    let mut queued = 0;
    for hook in hooks {
        let id: Uuid = hook.get("id");
        let wanted: Vec<String> = hook.get("events");
        let cursor: i64 = hook.get("cursor");
        if cursor >= last {
            continue;
        }
        if cursor < oldest {
            tracing::warn!(%ws, webhook = %id, "changes left the log before they were queued");
        }
        let actions = st.store.actions(ws, cursor.max(oldest), last, PAGE).await?;
        let upto = match actions.last() {
            Some(a) if actions.len() == PAGE => a.sync_id,
            _ => last,
        };
        // A webhook whose creator stopped administering the workspace hears nothing.
        let happened = match admin_groups(st, ws, hook.get("created_by")).await? {
            Some((ctx, groups)) => {
                let seen = view(st, &ctx).await.map_err(|e| anyhow::anyhow!(e.1))?;
                events(&seen, &actions, &groups, &wanted)
            }
            None => vec![],
        };
        let mut tx = st.pg.begin().await?;
        let moved = sqlx::query("UPDATE webhooks SET cursor = $3 WHERE id = $1 AND cursor = $2")
            .bind(id)
            .bind(cursor)
            .bind(upto)
            .execute(&mut *tx)
            .await?;
        if moved.rows_affected() == 0 {
            continue; // another replica queued this stretch
        }
        for e in happened {
            let delivery = Uuid::now_v7();
            let body = json!({
                "id": delivery,
                "event": e.kind,
                "action": e.action,
                "workspace_id": ws,
                "sync_id": e.sync_id,
                "actor_id": e.actor,
                "created_at": e.at,
                "changed": e.changed,
                "data": e.data,
            });
            let added = sqlx::query(
                "INSERT INTO webhook_deliveries
                     (id, webhook_id, sync_id, event, body, created_at, next_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $6)
                 ON CONFLICT (webhook_id, sync_id) DO NOTHING",
            )
            .bind(delivery)
            .bind(id)
            .bind(e.sync_id)
            .bind(e.kind)
            .bind(body.to_string())
            .bind(now_ms)
            .execute(&mut *tx)
            .await?;
            queued += added.rows_affected() as usize;
        }
        tx.commit().await?;
    }
    Ok(queued)
}
