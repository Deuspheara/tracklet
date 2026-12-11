//! `POST /webhooks/github/{hook}`: the one endpoint strangers may reach. In order: rate limit per
//! address, a known hook, content type and size, a bounded read, the signature over the exact
//! bytes, a rate limit per hook, then replay protection and the change itself under a per
//! workspace lock. Nothing of the payload is read before its signature has been checked.
//!
//! Owns: `Guard`, `MAX_BODY`, `receive`. Tables: `github_integrations`, `github_deliveries`.
//! Not allowed: answering with anything about the workspace beyond counts of what changed.
use super::payload::{self, Event};
use super::{apply, secret};
use crate::{error::*, ratelimit::RateLimiter, state::*, throttle::ClientIp};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::post,
};
use parking_lot::Mutex;
use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Largest delivery accepted. Pull request and push events are far smaller.
pub const MAX_BODY: usize = 5 << 20;
const READ_TIMEOUT: Duration = Duration::from_secs(15);
/// Deliveries held in memory or being applied at once.
const AT_ONCE: usize = 12;
/// Deliveries one address may have in memory before their signature has been checked, so that
/// one stranger sending slowly cannot hold every slot (TRK-285).
const UNPROVEN_PER_ADDRESS: usize = 4;
/// Requests per second from one address (bursts of twice that).
const PER_ADDRESS: f64 = 30.0;
/// Correctly signed deliveries per second of one hook (bursts of twice that).
const PER_HOOK: f64 = 20.0;
/// Deliveries per second from one address that many customers share (gitlab.com), checked before
/// the cheap verification; each verified connection then has `PER_HOOK`.
const PER_SHARED_ADDRESS: f64 = 1000.0;

/// Limits shared by all deliveries of this process.
pub struct Guard {
    slots: Arc<Semaphore>,
    unproven: Unproven,
    addresses: RateLimiter,
    shared_addresses: RateLimiter,
    hooks: RateLimiter,
    /// One delivery per workspace at a time in this process, so that waiting ones hold no
    /// database connection.
    turns: Mutex<HashMap<Uuid, Arc<tokio::sync::Mutex<()>>>>,
}

type Unproven = Arc<Mutex<HashMap<String, usize>>>;

/// Room for one delivery, held while this lives.
pub(crate) struct Slot {
    _permit: tokio::sync::OwnedSemaphorePermit,
    share: Option<Share>,
}

impl Slot {
    /// The sender is who it says: the delivery no longer counts against its address.
    pub(crate) fn proven(&mut self) {
        self.share = None;
    }
}

/// One of an address's unproven deliveries, given back when dropped.
struct Share {
    counts: Unproven,
    address: String,
}

impl Drop for Share {
    fn drop(&mut self) {
        let mut counts = self.counts.lock();
        if let Some(n) = counts.get_mut(&self.address) {
            *n -= 1;
            if *n == 0 {
                counts.remove(&self.address);
            }
        }
    }
}

impl Guard {
    /// Whether `address` may send another delivery now.
    /// `shared`: the sender is one many customers deliver from.
    pub(crate) fn allow_address(&self, address: &str, shared: bool) -> bool {
        if shared {
            return self.shared_addresses.allow(address.as_bytes());
        }
        self.addresses.allow(address.as_bytes())
    }

    /// Whether one verified connection (or hook) may deliver again now.
    pub(crate) fn allow_hook(&self, key: &[u8]) -> bool {
        self.hooks.allow(key)
    }

    /// Room to hold one more delivery in memory. `unproven`: the sender's address while
    /// nothing has shown who it is.
    pub(crate) fn slot(&self, unproven: Option<&str>) -> Option<Slot> {
        let share = match unproven {
            Some(address) => {
                let mut counts = self.unproven.lock();
                let n = counts.entry(address.to_string()).or_default();
                if *n >= UNPROVEN_PER_ADDRESS {
                    return None;
                }
                *n += 1;
                Some(Share {
                    counts: self.unproven.clone(),
                    address: address.to_string(),
                })
            }
            None => None,
        };
        let _permit = self.slots.clone().try_acquire_owned().ok()?;
        Some(Slot { _permit, share })
    }

    /// The turn of workspace `ws` (as many entries as there are connected workspaces).
    pub(super) fn turn(&self, ws: Uuid) -> Arc<tokio::sync::Mutex<()>> {
        self.turns.lock().entry(ws).or_default().clone()
    }
}

impl Default for Guard {
    fn default() -> Self {
        Guard {
            slots: Arc::new(Semaphore::new(AT_ONCE)),
            unproven: Default::default(),
            addresses: RateLimiter::new(PER_ADDRESS),
            shared_addresses: RateLimiter::new(PER_SHARED_ADDRESS),
            hooks: RateLimiter::new(PER_HOOK),
            turns: Default::default(),
        }
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/webhooks/github/{hook}", post(receive))
}

fn refuse(status: StatusCode, why: &str) -> ApiError {
    ApiError(status, why.into())
}

fn too_many() -> ApiError {
    refuse(StatusCode::TOO_MANY_REQUESTS, "too many deliveries")
}

fn unknown() -> ApiError {
    ApiError::not_found("no such webhook")
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

/// Remember, for the settings page, what happened to the latest delivery.
async fn note(pg: &sqlx::PgPool, ws: Uuid, what: &str) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE github_integrations SET last_delivery_at = now(), last_delivery = $2
         WHERE workspace_id = $1",
        ws,
        what
    )
    .execute(pg)
    .await?;
    Ok(())
}

async fn receive(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    Path(hook): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> ApiResult<Json<J>> {
    if !st.webhooks.addresses.allow(address.as_bytes()) {
        return Err(too_many());
    }
    let key = st.cfg.secret_key.as_deref().ok_or_else(unknown)?;
    let hook: Uuid = hook.parse().map_err(|_| unknown())?;
    let found = sqlx::query!(
        "SELECT workspace_id, secret_salt FROM github_integrations WHERE hook_id = $1",
        hook
    )
    .fetch_optional(&st.pg)
    .await?
    .ok_or_else(unknown)?;
    let ws = found.workspace_id;
    let json_body = text(&headers, header::CONTENT_TYPE.as_str())
        .is_some_and(|t| t.split(';').next() == Some("application/json"));
    if !json_body {
        return Err(refuse(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "set the webhook's content type to application/json",
        ));
    }
    let signature = text(&headers, "x-hub-signature-256")
        .ok_or_else(|| refuse(StatusCode::UNAUTHORIZED, "the delivery is not signed"))?;
    let large = || refuse(StatusCode::PAYLOAD_TOO_LARGE, "the delivery is too large");
    let declared =
        text(&headers, header::CONTENT_LENGTH.as_str()).and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|l| l > MAX_BODY) {
        return Err(large());
    }
    let mut slot = st
        .webhooks
        .slot(Some(&address))
        .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "busy, deliver again"))?;
    let bytes = tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_BODY))
        .await
        .map_err(|_| {
            refuse(
                StatusCode::REQUEST_TIMEOUT,
                "the delivery arrived too slowly",
            )
        })?
        .map_err(|_| large())?;
    let secret = secret::webhook_secret(key, ws, hook, &found.secret_salt);
    if !secret::verify(&secret, &bytes, signature) {
        // At most one write a minute, however many bad requests arrive.
        sqlx::query!(
            "UPDATE github_integrations SET rejected_at = now()
             WHERE workspace_id = $1
               AND (rejected_at IS NULL OR rejected_at < now() - interval '1 minute')",
            ws
        )
        .execute(&st.pg)
        .await?;
        return Err(refuse(
            StatusCode::UNAUTHORIZED,
            "the signature does not match the webhook's secret",
        ));
    }
    slot.proven();
    if !st.webhooks.hooks.allow(hook.as_bytes()) {
        return Err(too_many());
    }
    let name = text(&headers, "x-github-event")
        .ok_or_else(|| ApiError::bad("the X-GitHub-Event header is missing"))?;
    let event = payload::parse(name, &bytes).map_err(ApiError::bad)?;
    match event {
        Event::Ping => {
            note(&st.pg, ws, "ping").await?;
            Ok(Json(json!({ "ok": true })))
        }
        Event::Ignored(why) => Ok(Json(json!({ "ok": true, "ignored": why }))),
        Event::Pull(_) | Event::Push(_) => {
            // One delivery of a workspace at a time: here first, then across replicas.
            let turn = st.webhooks.turn(ws);
            let _turn = turn.lock().await;
            let mut lock = super::lock(&st.pg, ws).await?;
            // The signature covers only the body, so that is what identifies a delivery.
            let hash = Sha256::digest(&bytes).to_vec();
            let seen = sqlx::query!(
                r#"SELECT EXISTS(SELECT 1 FROM github_deliveries
                                 WHERE workspace_id = $1 AND body_hash = $2) AS "seen!""#,
                ws,
                hash
            )
            .fetch_one(&mut *lock)
            .await?
            .seen;
            if seen {
                return Ok(Json(json!({ "ok": true, "duplicate": true })));
            }
            let github = connectors::Provider::Github;
            let done = apply::apply(&st, ws, github.name(), &event).await?;
            // Recorded only now: a delivery that failed can be sent again.
            let recorded = sqlx::query!(
                "INSERT INTO github_deliveries (workspace_id, body_hash)
                 SELECT workspace_id, $2 FROM github_integrations WHERE workspace_id = $1
                 ON CONFLICT DO NOTHING",
                ws,
                hash
            )
            .execute(&mut *lock)
            .await?;
            lock.commit().await?;
            if recorded.rows_affected() > 0 {
                let what = format!("{name}: {} linked, {} moved", done.linked, done.moved);
                note(&st.pg, ws, &what).await?;
            }
            Ok(Json(
                json!({ "ok": true, "linked": done.linked, "moved": done.moved }),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_unproven_address_cannot_hold_every_slot() {
        let guard = Guard::default();
        let mut held: Vec<Slot> = (0..UNPROVEN_PER_ADDRESS)
            .map(|_| guard.slot(Some("192.0.2.1")).expect("room"))
            .collect();
        assert!(guard.slot(Some("192.0.2.1")).is_none());
        assert!(guard.slot(Some("192.0.2.2")).is_some());
        // Once the signature holds, the delivery is no longer the address's to answer for.
        held[0].proven();
        held.push(guard.slot(Some("192.0.2.1")).expect("room again"));
        // The total stays bounded whoever asks, and a refusal gives its share back.
        while held.len() < AT_ONCE {
            held.push(guard.slot(None).expect("room"));
        }
        assert!(guard.slot(Some("192.0.2.3")).is_none());
        assert!(guard.unproven.lock().get("192.0.2.3").is_none());
        drop(held);
        assert!(guard.unproven.lock().is_empty());
    }
}
