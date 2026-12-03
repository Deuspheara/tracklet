//! Reading the change log into deliveries, once per workspace per turn. Each webhook has its own
//! cursor, moved in the same transaction that stores its deliveries, so a change is queued once
//! even with several replicas looking.
//!
//! The log is read once from the oldest cursor; webhooks are grouped by whose eyes they see
//! with (a person's groups include the person, so a view is one person's), one view is built per
//! person who has something to see, and events are computed once per person and cursor and fanned
//! out to their webhooks. A subscription hears nothing whose changes all came from its own app or
//! key.
//!
//! Owns: `collect`, `admin_groups`, `body`. Tables: `webhooks`, `webhook_deliveries`.
use super::events::{Event, events};
use super::filter::Filter;
use crate::api::view;
use crate::change_origins::{self, Origin};
use crate::state::AppState;
use model::ROLE_ADMIN;
use serde_json::json;
use sqlx::Row as _;
use std::collections::HashMap;
use sync_server::{AuthCtx, Scopes, Store};
use uuid::Uuid;

/// Changes read for a workspace in one go.
const PAGE: usize = 500;
/// What a webhook's body says it is: bump only with a new shape (additions keep it).
pub(super) const VERSION: i64 = 1;

/// Whose eyes: the context and groups `user` reads with.
async fn reader(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
) -> anyhow::Result<(AuthCtx, Vec<Uuid>, Option<i64>)> {
    let ctx = AuthCtx {
        user_id: user,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    let p = st.engine.principal(&ctx).await?;
    Ok((ctx, p.groups, p.role))
}

/// The groups `user` reads while they administer `ws`; `None` once they do not.
pub(super) async fn admin_groups(
    st: &AppState,
    ws: Uuid,
    user: Uuid,
) -> anyhow::Result<Option<(AuthCtx, Vec<Uuid>)>> {
    let (ctx, groups, role) = reader(st, ws, user).await?;
    let admin = role.is_some_and(|r| r >= ROLE_ADMIN);
    Ok(admin.then_some((ctx, groups)))
}

/// Whether `user` is still in `ws` (a subscription delivers only while its owner is).
pub(super) async fn member(st: &AppState, ws: Uuid, user: Uuid) -> anyhow::Result<bool> {
    Ok(reader(st, ws, user).await?.2.is_some())
}

struct Hook {
    id: Uuid,
    /// Hears only while its creator administers: an admin's webhook, and the rows that post
    /// through a connection (`chat`, `sentry`: ADR 0032).
    admin: bool,
    /// `admin`, `subscription`, `chat` or `sentry`.
    kind: String,
    owner: Uuid,
    wanted: Vec<String>,
    cursor: i64,
    filter: Filter,
    /// The app or key that owns a subscription.
    own: Option<Origin>,
}

pub(super) async fn collect(st: &AppState, ws: Uuid, now_ms: i64) -> anyhow::Result<usize> {
    let rows = sqlx::query(
        "SELECT id, kind, events, created_by, cursor, team_id, grant_id, token_id,
                actions, states, statuses, changed FROM webhooks
         WHERE workspace_id = $1 AND enabled",
    )
    .bind(ws)
    .fetch_all(&st.pg)
    .await?;
    let last = st.store.last_sync_id(ws).await?;
    let hooks: Vec<Hook> = rows
        .iter()
        .map(|h| {
            let grant: Option<Uuid> = h.get("grant_id");
            let token: Option<Uuid> = h.get("token_id");
            Hook {
                id: h.get("id"),
                admin: matches!(
                    h.get::<String, _>("kind").as_str(),
                    "admin" | "chat" | "sentry"
                ),
                kind: h.get("kind"),
                owner: h.get("created_by"),
                wanted: h.get("events"),
                cursor: h.get("cursor"),
                filter: Filter {
                    actions: h.get("actions"),
                    team: h.get("team_id"),
                    states: h.get("states"),
                    statuses: h.get("statuses"),
                    changed: h.get("changed"),
                },
                own: grant.map(Origin::Grant).or(token.map(Origin::Key)),
            }
        })
        .filter(|h| h.cursor < last)
        .collect();
    let Some(from) = hooks.iter().map(|h| h.cursor).min() else {
        return Ok(0);
    };
    let oldest = st.store.min_retained(ws).await?;
    if from < oldest {
        tracing::warn!(%ws, "changes left the log before they were queued");
    }
    let actions = st.store.actions(ws, from.max(oldest), last, PAGE).await?;
    let upto = match actions.last() {
        Some(a) if actions.len() == PAGE => a.sync_id,
        _ => last,
    };
    let txs: Vec<Uuid> = actions.iter().map(|a| a.tx_id).collect();
    let origins = change_origins::of_transactions(st, ws, &txs).await?;
    let wanted_all: Vec<String> = super::EVENTS.iter().map(|e| e.to_string()).collect();

    // One reader, one view, one computation per cursor.
    let mut by_owner: HashMap<Uuid, Vec<&Hook>> = HashMap::new();
    for h in &hooks {
        by_owner.entry(h.owner).or_default().push(h);
    }
    let mut queued = 0;
    for (owner, owned) in by_owner {
        let (ctx, groups, role) = reader(st, ws, owner).await?;
        let seen_by = |h: &Hook| match role {
            // An admin webhook hears nothing once its creator stops administering.
            _ if h.admin => role.is_some_and(|r| r >= ROLE_ADMIN),
            Some(_) => true,
            None => false,
        };
        let visible = actions
            .iter()
            .any(|a| a.groups.iter().any(|g| groups.contains(g)));
        let seen = if visible && owned.iter().any(|h| seen_by(h)) {
            Some(view(st, &ctx).await.map_err(|e| anyhow::anyhow!(e.1))?)
        } else {
            None
        };
        let mut computed: HashMap<i64, Vec<Event>> = HashMap::new();
        for h in owned.into_iter().filter(|h| h.cursor < upto) {
            let happened: &[Event] = match &seen {
                Some(view) if seen_by(h) => computed.entry(h.cursor).or_insert_with(|| {
                    let after: Vec<_> = actions
                        .iter()
                        .filter(|a| a.sync_id > h.cursor && a.sync_id <= upto)
                        .cloned()
                        .collect();
                    events(view, &after, &groups, &wanted_all, &origins)
                }),
                _ => &[],
            };
            queued += store(st, ws, h, happened, upto, now_ms).await?;
        }
    }
    Ok(queued)
}

/// Keep `hook`'s share of `happened` as deliveries and move its cursor to `upto`.
async fn store(
    st: &AppState,
    ws: Uuid,
    hook: &Hook,
    happened: &[Event],
    upto: i64,
    now_ms: i64,
) -> anyhow::Result<usize> {
    let mut tx = st.pg.begin().await?;
    let moved = sqlx::query("UPDATE webhooks SET cursor = $3 WHERE id = $1 AND cursor = $2")
        .bind(hook.id)
        .bind(hook.cursor)
        .bind(upto)
        .execute(&mut *tx)
        .await?;
    if moved.rows_affected() == 0 {
        return Ok(0); // another replica queued this stretch
    }
    let mut queued = 0;
    for e in happened {
        let kept = hook.wanted.iter().any(|w| w == e.kind)
            && hook.filter.allows_event(e)
            && !hook.own.is_some_and(|o| e.only_from(o));
        // What Sentry itself changed is not told back to it.
        let echo = hook.kind == "sentry" && e.actor == model::connector_actor_id(ws, "sentry");
        if !kept || echo {
            continue;
        }
        let delivery = Uuid::now_v7();
        let added = sqlx::query(
            "INSERT INTO webhook_deliveries
                 (id, webhook_id, sync_id, event, body, created_at, next_at)
             VALUES ($1, $2, $3, $4, $5, $6, $6)
             ON CONFLICT (webhook_id, sync_id) DO NOTHING",
        )
        .bind(delivery)
        .bind(hook.id)
        .bind(e.sync_id)
        .bind(e.kind)
        .bind(match hook.kind.as_str() {
            // Read again when sent: only what names the issue is kept.
            "chat" | "sentry" => json!({
                "issue": e.data["id"],
                "action": e.action,
                "changed": e.changed,
                "actor": e.actor,
            })
            .to_string(),
            _ => body(delivery, ws, e).to_string(),
        })
        .bind(now_ms)
        .execute(&mut *tx)
        .await?;
        queued += added.rows_affected() as usize;
    }
    tx.commit().await?;
    Ok(queued)
}

/// A delivery's body: the same shape as an item of the polling lists (`triggers`).
pub(super) fn body(delivery: Uuid, ws: Uuid, e: &Event) -> serde_json::Value {
    json!({
        "id": delivery,
        "version": VERSION,
        "event": e.kind,
        "action": e.action,
        "workspace_id": ws,
        "sync_id": e.sync_id,
        "actor_id": e.actor,
        "origin": { "kind": e.origin_kind() },
        "created_at": e.at,
        "changed": e.changed,
        "data": e.data,
    })
}
