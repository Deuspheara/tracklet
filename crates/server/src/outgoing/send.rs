//! Sending queued deliveries. Each webhook's go out oldest first; any answer other than 2xx is
//! tried again later (the rest of that round with it), further apart each time, and given up
//! after the last wait.
//!
//! Owns: `deliver`, `BACKOFF_MS`. Tables: `webhooks`, `webhook_deliveries`.
//! A subscription's address that answers 410 Gone ends the subscription.
//! Not allowed: following a redirect, reading an answer's body, logging a secret.
use super::address;
use crate::state::AppState;
use futures::future::join_all;
use sqlx::Row as _;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;
use uuid::Uuid;

/// Waits after the first, second, … failed attempt: one more failure gives up.
pub(super) const BACKOFF_MS: [i64; 5] = [
    60_000,
    5 * 60_000,
    30 * 60_000,
    2 * 3_600_000,
    12 * 3_600_000,
];
/// How long a claimed delivery is left to its sender before another may take it.
const LEASE_MS: i64 = 15 * 60_000;
/// Deliveries taken in one go.
const BATCH: i64 = 50;
const TIMEOUT: Duration = Duration::from_secs(10);

struct Due {
    id: Uuid,
    event: String,
    body: String,
    attempts: i32,
    order: (i64, i64),
}

struct Hook {
    workspace: Uuid,
    url: String,
    salt: Vec<u8>,
    /// `admin`, `subscription`, `chat` or `sentry`.
    kind: String,
    connection: Option<Uuid>,
    /// The team a `chat` row posts the news of.
    team: Option<Uuid>,
}

/// A client that can only reach what `url` was checked to be.
async fn client(url: &str, allow_private: bool) -> Result<(reqwest::Client, url::Url), String> {
    pinned_client(url, allow_private, TIMEOUT).await
}

/// A client that can only reach what `url` was checked to be (`address::check`, then each
/// address its name resolves to), follows no redirect and uses no proxy.
pub(crate) async fn pinned_client(
    url: &str,
    allow_private: bool,
    timeout: Duration,
) -> Result<(reqwest::Client, url::Url), String> {
    let url = address::check(url, allow_private)?;
    let mut make = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(timeout);
    if let (false, Some(url::Host::Domain(name))) = (allow_private, url.host()) {
        let port = url.port_or_known_default().unwrap_or(443);
        let found: Vec<SocketAddr> = tokio::net::lookup_host((name, port))
            .await
            .map_err(|_| "the name does not resolve".to_string())?
            .collect();
        if found.is_empty() || !found.iter().all(|a| address::is_public(a.ip())) {
            return Err("the name resolves to a private address".into());
        }
        make = make.resolve_to_addrs(name, &found);
    }
    Ok((make.build().map_err(|e| e.to_string())?, url))
}

/// One attempt: the status the address answered with, or why there was none.
async fn attempt(st: &AppState, id: Uuid, hook: &Hook, d: &Due) -> Result<u16, String> {
    // Rows that post through a connection have senders of their own and no address.
    match hook.kind.as_str() {
        "chat" | "sentry" => {
            let body: serde_json::Value =
                serde_json::from_str(&d.body).map_err(|_| "not a delivery".to_string())?;
            return if hook.kind == "chat" {
                crate::integrations::deliver_chat(
                    st,
                    hook.workspace,
                    hook.connection,
                    hook.team,
                    &hook.url,
                    &body,
                )
                .await
            } else {
                crate::integrations::sentry::deliver(st, hook.workspace, hook.connection, &body)
                    .await
            };
        }
        "admin" | "subscription" => {}
        _ => return Err("unknown kind of webhook".into()),
    }
    let key = st
        .cfg
        .secret_key
        .as_deref()
        .ok_or("the server has no SECRET_KEY")?;
    let secret = super::secret_of(key, hook.workspace, id, &hook.salt);
    let (client, url) = client(&hook.url, st.cfg.webhook_allow_private).await?;
    let answer = client
        .post(url)
        .header("content-type", "application/json")
        .header("user-agent", "Tracklet-Webhooks")
        .header("tracklet-event", &d.event)
        .header("tracklet-delivery", d.id.to_string())
        .header(
            "tracklet-signature",
            crate::github::secret::sign(&secret, d.body.as_bytes()),
        )
        .body(d.body.clone())
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "no answer in time".to_string()
            } else {
                "could not connect".to_string()
            }
        })?;
    Ok(answer.status().as_u16())
}

/// Send one webhook's claimed deliveries until one fails; the rest wait for its retry.
async fn send_to(st: &AppState, id: Uuid, mut due: Vec<Due>, now_ms: i64) -> sqlx::Result<usize> {
    let found = sqlx::query(
        "SELECT workspace_id, url, secret_salt, kind, created_by, connection_id, team_id
         FROM webhooks WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&st.pg)
    .await?;
    let Some(row) = found else { return Ok(0) };
    let hook = Hook {
        workspace: row.get("workspace_id"),
        url: row.get("url"),
        salt: row.get("secret_salt"),
        kind: row.get("kind"),
        connection: row.get("connection_id"),
        team: row.get("team_id"),
    };
    // What was queued for a subscription is not sent once its owner left the workspace.
    let owner: Uuid = row.get("created_by");
    let subscription = hook.kind == "subscription";
    // A row that posts through a connection is sent only while its admin administers.
    if matches!(hook.kind.as_str(), "admin" | "chat" | "sentry")
        && super::queue::admin_groups(st, hook.workspace, owner)
            .await
            .ok()
            .flatten()
            .is_none()
    {
        for d in &due {
            sqlx::query("UPDATE webhook_deliveries SET next_at = NULL, outcome = $2 WHERE id = $1")
                .bind(d.id)
                .bind("whoever chose it no longer administers the workspace")
                .execute(&st.pg)
                .await?;
        }
        return Ok(0);
    }
    if subscription
        && !super::queue::member(st, hook.workspace, owner)
            .await
            .unwrap_or(false)
    {
        for d in &due {
            sqlx::query("UPDATE webhook_deliveries SET next_at = NULL, outcome = $2 WHERE id = $1")
                .bind(d.id)
                .bind("its owner left the workspace")
                .execute(&st.pg)
                .await?;
        }
        return Ok(0);
    }
    due.sort_by_key(|d| d.order);
    let mut accepted = 0;
    let mut held_until = None;
    for d in due {
        if let Some(at) = held_until {
            sqlx::query("UPDATE webhook_deliveries SET next_at = $2 WHERE id = $1")
                .bind(d.id)
                .bind(at)
                .execute(&st.pg)
                .await?;
            continue;
        }
        let result = attempt(st, id, &hook, &d).await;
        // "Gone" is how a platform says nobody listens any more (REST hooks): a subscription
        // ends with it, so it neither retries for a day nor counts against the caps. An admin's
        // webhook is only ever removed by an admin.
        if subscription && matches!(result, Ok(410)) {
            sqlx::query("DELETE FROM webhooks WHERE id = $1 AND kind = 'subscription'")
                .bind(id)
                .execute(&st.pg)
                .await?;
            return Ok(accepted);
        }
        let ok = matches!(result, Ok(200..=299));
        let outcome = result.map_or_else(|why| why, |status| format!("HTTP {status}"));
        let wait = BACKOFF_MS.get(d.attempts as usize);
        let next = (!ok).then(|| wait.map(|w| now_ms + w)).flatten();
        sqlx::query(
            "UPDATE webhook_deliveries
             SET attempts = attempts + 1, next_at = $2, delivered_at = $3, outcome = $4
             WHERE id = $1",
        )
        .bind(d.id)
        .bind(next)
        .bind(ok.then_some(now_ms))
        .bind(outcome)
        .execute(&st.pg)
        .await?;
        if ok {
            accepted += 1;
        } else {
            held_until = Some(now_ms + wait.copied().unwrap_or(BACKOFF_MS[0]));
        }
    }
    Ok(accepted)
}

pub(super) async fn deliver(st: &AppState, now_ms: i64) -> anyhow::Result<usize> {
    let claimed = sqlx::query(
        "UPDATE webhook_deliveries SET next_at = $2
         WHERE id IN (
             SELECT d.id FROM webhook_deliveries d
             JOIN webhooks w ON w.id = d.webhook_id
             WHERE w.enabled AND d.next_at <= $1
               -- Nothing overtakes an earlier delivery of its webhook that is to be tried again.
               AND NOT EXISTS (
                   SELECT 1 FROM webhook_deliveries e
                   WHERE e.webhook_id = d.webhook_id AND e.next_at > $1 AND e.attempts > 0
                     AND (coalesce(e.sync_id, 0), e.created_at)
                         < (coalesce(d.sync_id, 0), d.created_at))
             ORDER BY d.sync_id NULLS FIRST, d.created_at
             LIMIT $3
             FOR UPDATE OF d SKIP LOCKED)
         RETURNING id, webhook_id, event, body, attempts, sync_id, created_at",
    )
    .bind(now_ms)
    .bind(now_ms + LEASE_MS)
    .bind(BATCH)
    .fetch_all(&st.pg)
    .await?;
    let mut by_hook: HashMap<Uuid, Vec<Due>> = HashMap::new();
    for r in claimed {
        let sync_id: Option<i64> = r.get("sync_id");
        by_hook.entry(r.get("webhook_id")).or_default().push(Due {
            id: r.get("id"),
            event: r.get("event"),
            body: r.get("body"),
            attempts: r.get("attempts"),
            order: (sync_id.unwrap_or(0), r.get("created_at")),
        });
    }
    let sends = by_hook
        .into_iter()
        .map(|(id, due)| send_to(st, id, due, now_ms));
    let mut accepted = 0;
    for done in join_all(sends).await {
        accepted += done?;
    }
    Ok(accepted)
}
