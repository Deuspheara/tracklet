//! The queries behind registered webhooks and subscriptions.
//!
//! Owns: the SQL of `admin` and `subscriptions` (`webhooks`, `webhook_deliveries`). Not allowed:
//! routes, checks or anything about a response.
use super::filter::Filter;
use sqlx::{PgPool, Row as _, postgres::PgRow};
use uuid::Uuid;

/// The workspace's registered webhooks with their latest delivery and what waits or failed.
pub(super) async fn registered(pg: &PgPool, ws: Uuid) -> sqlx::Result<Vec<PgRow>> {
    sqlx::query(
        "SELECT w.id, w.url, w.events, w.enabled, w.created_by, w.created_at,
                (SELECT count(*) FROM webhook_deliveries d
                 WHERE d.webhook_id = w.id AND d.next_at IS NOT NULL) AS waiting,
                (SELECT count(*) FROM webhook_deliveries d
                 WHERE d.webhook_id = w.id AND d.next_at IS NULL AND d.delivered_at IS NULL)
                 AS failed,
                l.outcome, l.at, l.ok
         FROM webhooks w
         LEFT JOIN LATERAL (
             SELECT d.outcome, COALESCE(d.delivered_at, d.created_at) AS at,
                    d.delivered_at IS NOT NULL AS ok
             FROM webhook_deliveries d
             WHERE d.webhook_id = w.id AND d.attempts > 0
             ORDER BY d.created_at DESC, d.sync_id DESC NULLS LAST LIMIT 1
         ) l ON true
         WHERE w.workspace_id = $1 AND w.kind = 'admin'
         ORDER BY w.created_at, w.id",
    )
    .bind(ws)
    .fetch_all(pg)
    .await
}

pub(super) async fn count_registered(pg: &PgPool, ws: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM webhooks WHERE workspace_id = $1 AND kind = 'admin'")
        .bind(ws)
        .fetch_one(pg)
        .await
}

/// A webhook as it is first stored.
pub(super) struct New<'a> {
    pub(super) id: Uuid,
    pub(super) workspace: Uuid,
    pub(super) url: &'a str,
    pub(super) events: &'a [String],
    pub(super) salt: &'a [u8],
    pub(super) by: Uuid,
    pub(super) created_at: i64,
    /// The last change it will not hear of.
    pub(super) cursor: i64,
}

/// Store a webhook an administrator registered.
pub(super) async fn register(pg: &PgPool, new: New<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO webhooks
             (id, workspace_id, url, events, secret_salt, created_by, created_at, cursor)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(new.id)
    .bind(new.workspace)
    .bind(new.url)
    .bind(new.events)
    .bind(new.salt)
    .bind(new.by)
    .bind(new.created_at)
    .bind(new.cursor)
    .execute(pg)
    .await?;
    Ok(())
}

/// What to change of a registered webhook; `None` keeps the value.
pub(super) struct Change {
    pub(super) url: Option<String>,
    pub(super) events: Option<Vec<String>>,
    pub(super) enabled: Option<bool>,
    /// Where it starts again if this turns it on.
    pub(super) cursor: i64,
}

/// False when `ws` has no such webhook.
pub(super) async fn change(pg: &PgPool, ws: Uuid, id: Uuid, c: Change) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE webhooks SET
             url = COALESCE($3, url),
             events = COALESCE($4, events),
             cursor = CASE WHEN $5 AND NOT enabled THEN $6 ELSE cursor END,
             enabled = COALESCE($5, enabled)
         WHERE id = $1 AND workspace_id = $2 AND kind = 'admin'",
    )
    .bind(id)
    .bind(ws)
    .bind(c.url)
    .bind(c.events)
    .bind(c.enabled)
    .bind(c.cursor)
    .execute(pg)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// False when `ws` has no such webhook.
pub(super) async fn remove(pg: &PgPool, ws: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let gone =
        sqlx::query("DELETE FROM webhooks WHERE id = $1 AND workspace_id = $2 AND kind = 'admin'")
            .bind(id)
            .bind(ws)
            .execute(pg)
            .await?;
    Ok(gone.rows_affected() > 0)
}

/// False when `ws` has no such webhook.
pub(super) async fn resalt(pg: &PgPool, ws: Uuid, id: Uuid, salt: &[u8]) -> sqlx::Result<bool> {
    let done =
        sqlx::query("UPDATE webhooks SET secret_salt = $3 WHERE id = $1 AND workspace_id = $2 AND kind = 'admin'")
            .bind(id)
            .bind(ws)
            .bind(salt)
            .execute(pg)
            .await?;
    Ok(done.rows_affected() > 0)
}

/// Whether a registered webhook is on; `None`: `ws` has no such one.
pub(super) async fn is_on(pg: &PgPool, ws: Uuid, id: Uuid) -> sqlx::Result<Option<bool>> {
    let found = sqlx::query(
        "SELECT enabled FROM webhooks WHERE id = $1 AND workspace_id = $2 AND kind = 'admin'",
    )
    .bind(id)
    .bind(ws)
    .fetch_optional(pg)
    .await?;
    Ok(found.map(|r| r.get("enabled")))
}

/// Queue a "ping" for `hook`, due now.
pub(super) async fn queue_ping(
    pg: &PgPool,
    delivery: Uuid,
    hook: Uuid,
    body: String,
    now: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO webhook_deliveries (id, webhook_id, event, body, created_at, next_at)
         VALUES ($1, $2, 'ping', $3, $4, $4)",
    )
    .bind(delivery)
    .bind(hook)
    .bind(body)
    .bind(now)
    .execute(pg)
    .await?;
    Ok(())
}

/// Who a subscription belongs to: an app's grant or a key's token.
pub(super) type Owner = (Option<Uuid>, Option<Uuid>);

/// How many subscriptions `ws` holds: of this owner, of this person, and in all.
pub(super) async fn subscription_counts(
    pg: &PgPool,
    ws: Uuid,
    (grant, token): Owner,
    person: Uuid,
) -> sqlx::Result<(i64, i64, i64)> {
    let counts = sqlx::query(
        "SELECT
             count(*) FILTER (WHERE grant_id IS NOT DISTINCT FROM $2 AND token_id IS NOT DISTINCT FROM $3) AS own,
             count(*) FILTER (WHERE created_by = $4) AS person,
             count(*) AS everyone
         FROM webhooks WHERE workspace_id = $1 AND kind = 'subscription'",
    )
    .bind(ws)
    .bind(grant)
    .bind(token)
    .bind(person)
    .fetch_one(pg)
    .await?;
    Ok((
        counts.get("own"),
        counts.get("person"),
        counts.get("everyone"),
    ))
}

pub(super) async fn subscribe(
    pg: &PgPool,
    new: New<'_>,
    (grant, token): Owner,
    filter: &Filter,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO webhooks
             (id, workspace_id, url, events, secret_salt, created_by, created_at, cursor, kind,
              grant_id, token_id, team_id, actions, states, statuses, changed)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'subscription', $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(new.id)
    .bind(new.workspace)
    .bind(new.url)
    .bind(new.events)
    .bind(new.salt)
    .bind(new.by)
    .bind(new.created_at)
    .bind(new.cursor)
    .bind(grant)
    .bind(token)
    .bind(filter.team)
    .bind(&filter.actions)
    .bind(&filter.states)
    .bind(&filter.statuses)
    .bind(&filter.changed)
    .execute(pg)
    .await?;
    Ok(())
}

/// The subscriptions of one key or app, oldest first.
pub(super) async fn subscriptions(
    pg: &PgPool,
    ws: Uuid,
    (grant, token): Owner,
) -> sqlx::Result<Vec<PgRow>> {
    sqlx::query(
        "SELECT id, url, events, team_id, created_at, actions, states, statuses, changed FROM webhooks
         WHERE workspace_id = $1 AND kind = 'subscription'
           AND grant_id IS NOT DISTINCT FROM $2 AND token_id IS NOT DISTINCT FROM $3
         ORDER BY created_at, id",
    )
    .bind(ws)
    .bind(grant)
    .bind(token)
    .fetch_all(pg)
    .await
}

/// False when this owner has no such subscription.
pub(super) async fn unsubscribe(
    pg: &PgPool,
    id: Uuid,
    (grant, token): Owner,
) -> sqlx::Result<bool> {
    let gone = sqlx::query(
        "DELETE FROM webhooks WHERE id = $1 AND kind = 'subscription'
           AND grant_id IS NOT DISTINCT FROM $2 AND token_id IS NOT DISTINCT FROM $3",
    )
    .bind(id)
    .bind(grant)
    .bind(token)
    .execute(pg)
    .await?;
    Ok(gone.rows_affected() > 0)
}
