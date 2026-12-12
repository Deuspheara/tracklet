//! Live updates: a Server-Sent Events stream that says which rows changed.
//!
//! The stream carries no data, only which rows, so the page refetches what it shows and
//! permissions stay in one place (the reads). Events: `change` with a `ChangeEvent`, `resync`
//! when there is no listing what changed (read everything again), and `ready` with a
//! `ReadyEvent` when the stream has started. Every event's id is the point of the log it covers:
//! a client that reconnects with it in `Last-Event-ID` is first told what it missed, then
//! `ready` says it `resumed`. A `ready` that did not resume means a change may have been missed.
//! A stream ends when its session does, or when the server shuts down; the browser reconnects by
//! itself.
//!
//! The stream also carries presence: who has an issue open, and whether they are writing. It is
//! the desktop's presence, passed over the same bus, and is never stored. Event: `presence` with
//! a `PresenceEvent`.
//! Owns: `GET /api/web/workspaces/{ws}/events`, `POST …/presence`, `Closing`. Depends on:
//! `changes` (what the log says to one reader).
use super::changes::{self, ChangeEvent};
use super::common::ErrorBody;
use super::session::WebAuth;
use super::workspace::{self, Workspace};
use crate::authz::is_member;
use crate::hub::HubEvent;
use crate::{error::*, state::*};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures::stream::{self, Stream};
use model::ModelKind;
use protocol::{Packet, Presence};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::time::Duration;
use sync_server::{AuthCtx, Principal, Store, authz};
use tokio::sync::{broadcast, watch};
use tokio::time::Interval;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// How often a quiet stream checks that its session still exists.
const SESSION_CHECK: Duration = Duration::from_secs(30);

/// Tells open streams to end.
pub struct Closing(watch::Sender<bool>);

impl Default for Closing {
    fn default() -> Self {
        Closing(watch::Sender::new(false))
    }
}

impl Closing {
    pub fn close(&self) {
        self.0.send_replace(true);
    }
}

/// The stream has started.
#[derive(Serialize, ToSchema)]
pub struct ReadyEvent {
    /// The point of the log the stream has reached.
    pub cursor: i64,
    /// Everything after `Last-Event-ID` has been told: what was read before it still holds,
    /// but for what the events before this one named.
    pub resumed: bool,
}

/// Where you are, said again every few seconds while it lasts.
#[derive(Deserialize, ToSchema)]
pub struct PresenceUpdate {
    /// The issue open in front of you; absent when you left it.
    pub issue_id: Option<Uuid>,
    /// Whether you are writing in it.
    #[serde(default)]
    pub typing: bool,
}

/// Where someone else is.
#[derive(Serialize, ToSchema)]
pub struct PresenceEvent {
    pub user_id: Uuid,
    pub issue_id: Option<Uuid>,
    pub typing: bool,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(events))
        .routes(routes!(announce))
}

/// Tell the others which issue you have open.
#[utoipa::path(post, path = "/workspaces/{ws}/presence", operation_id = "announcePresence",
    params(("ws" = Uuid, Path)),
    request_body = PresenceUpdate,
    responses((status = 204), (status = 401, body = ErrorBody), (status = 404, body = ErrorBody)))]
async fn announce(
    State(st): State<AppState>,
    WebAuth(auth): WebAuth,
    Path(ws): Path<Uuid>,
    Json(b): Json<PresenceUpdate>,
) -> ApiResult<StatusCode> {
    // Said often and answered with nothing: judged by the rows in memory, which every change
    // brings up to date, and by the workspace as of now only when those say no.
    if !workspace::held_allows(&st, &auth, ws, b.issue_id) {
        let fresh = Workspace::open(st.clone(), auth.clone(), ws).await?;
        if let Some(issue) = b.issue_id {
            fresh
                .row(ModelKind::Issue, issue)
                .ok_or_else(|| ApiError::not_found("issue not found"))?;
        }
    }
    let presence = Presence {
        user_id: auth.account_id,
        issue_id: b.issue_id,
        typing: b.typing,
        cursor: None,
    };
    st.hub.publish_presence(ws, &presence).await;
    Ok(StatusCode::NO_CONTENT)
}

struct Listener {
    st: AppState,
    auth: Authed,
    workspace: Uuid,
    principal: Principal,
    changes: broadcast::Receiver<HubEvent>,
    closing: watch::Receiver<bool>,
    check: Interval,
    /// The point of the log told so far.
    cursor: i64,
    /// What to say before listening: what was missed, then `ready`.
    first: VecDeque<Event>,
    /// The sync groups of issues presence has named, so each is looked up once.
    groups: HashMap<Uuid, Vec<Uuid>>,
}

/// Changes to what you can read, as they are committed.
#[utoipa::path(get, path = "/workspaces/{ws}/events", operation_id = "watchWorkspace",
    params(("ws" = Uuid, Path)),
    responses((status = 200, content_type = "text/event-stream", body = ChangeEvent), (status = 401, body = ErrorBody)))]
async fn events(
    ws: Workspace,
    headers: HeaderMap,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let st = ws.state().clone();
    // Listening starts before the log is read, so nothing falls between the two.
    let changes = st
        .hub
        .subscribe(ws.id())
        .await
        .map_err(ApiError::internal)?;
    let cursor = st.store.last_sync_id(ws.id()).await?;
    let missed = headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok());
    let mut first = VecDeque::new();
    let mut resumed = false;
    if let Some(from) = missed {
        let missed = changes::since(&st, ws.principal(), from, cursor).await?;
        resumed = !missed.resync;
        if !missed.is_empty() {
            first.extend(told(&missed));
        }
    }
    let ready = ReadyEvent { cursor, resumed };
    first.extend(
        Event::default()
            .event("ready")
            .id(cursor.to_string())
            .json_data(ready),
    );
    let listener = Listener {
        closing: st.web.closing.0.subscribe(),
        check: tokio::time::interval(SESSION_CHECK),
        principal: ws.principal().clone(),
        auth: ws.auth.clone(),
        workspace: ws.id(),
        changes,
        st,
        cursor,
        first,
        groups: HashMap::new(),
    };
    let stream = stream::unfold(listener, |mut l| async move {
        let event = l.next().await?;
        Some((Ok(event), l))
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

/// The event that tells `change`.
fn told(change: &ChangeEvent) -> Option<Event> {
    let event = Event::default().id(change.cursor.to_string());
    if change.resync {
        Some(event.event("resync").data("{}"))
    } else {
        event.event("change").json_data(change).ok()
    }
}

impl Listener {
    /// The next event to send, or `None` when the stream is over.
    async fn next(&mut self) -> Option<Event> {
        if let Some(event) = self.first.pop_front() {
            return Some(event);
        }
        loop {
            tokio::select! {
                // The block drops the borrow of the flag before the other branches run.
                _ = async { let _ = self.closing.wait_for(|closing| *closing).await; } => {
                    return None;
                }
                _ = self.check.tick() => {
                    if !self.st.token_alive(self.auth.token_id).await.unwrap_or(false) {
                        return None;
                    }
                }
                received = self.changes.recv() => match received {
                    Ok(HubEvent::Packet(packet)) => {
                        if let Some(event) = self.change(&packet).await? {
                            return Some(event);
                        }
                    }
                    Ok(HubEvent::Revoked(id)) if id == self.auth.token_id => return None,
                    Ok(HubEvent::Presence(presence)) => {
                        if let Some(event) = self.presence(presence).await {
                            return Some(event);
                        }
                    }
                    Ok(HubEvent::Revoked(_)) => {}
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        self.cursor = self.st.store.last_sync_id(self.workspace).await.ok()?;
                        return told(&ChangeEvent::everything(self.cursor));
                    }
                    Err(broadcast::error::RecvError::Closed) => return None,
                },
            }
        }
    }

    /// The event for someone else's presence, if it is on an issue the listener may read.
    async fn presence(&mut self, p: Presence) -> Option<Event> {
        if p.user_id == self.principal.user_id {
            return None;
        }
        if let Some(issue) = p.issue_id {
            if !self.groups.contains_key(&issue) {
                let found = self
                    .st
                    .store
                    .get(self.workspace, ModelKind::Issue, issue)
                    .await;
                self.groups.insert(issue, found.ok()??.groups);
            }
            if !authz::can_read(&self.principal, self.groups.get(&issue)?) {
                return None;
            }
        }
        let body = PresenceEvent {
            user_id: p.user_id,
            issue_id: p.issue_id,
            typing: p.typing,
        };
        Event::default().event("presence").json_data(body).ok()
    }

    /// The event for `packet`, if it holds anything the listener may read. The outer `None`
    /// ends the stream: the listener has lost access to the workspace.
    async fn change(&mut self, packet: &Packet) -> Option<Option<Event>> {
        if packet.to_sync_id <= self.cursor {
            return Some(None);
        }
        // A changed issue may have moved to a team with other readers.
        for action in &packet.actions {
            self.groups.remove(&action.model_id);
        }
        let me = self.principal.user_id;
        // A packet further on than what was told: the ones between did not arrive, or not yet.
        let gap = packet.from_sync_id > self.cursor;
        let memberships_changed = gap
            || packet.actions.iter().any(|a| {
                a.model == ModelKind::Membership && a.groups.contains(&self.principal.workspace_id)
            });
        let mut access_changed = changes::changes_access(&packet.actions, &self.principal);
        if memberships_changed || access_changed {
            let ctx = AuthCtx {
                user_id: me,
                workspace_id: self.workspace,
                scopes: self.auth.scopes,
                system: false,
                token: None,
            };
            let before = std::mem::replace(
                &mut self.principal,
                self.st.engine.principal(&ctx).await.ok()?,
            );
            if !is_member(self.principal.role) {
                return None;
            }
            access_changed |= before.groups != self.principal.groups;
        }
        let from = std::mem::replace(&mut self.cursor, packet.to_sync_id);
        let change = if access_changed {
            ChangeEvent::everything(self.cursor)
        } else if gap {
            changes::since(&self.st, &self.principal, from, self.cursor)
                .await
                .ok()?
        } else {
            let new: Vec<_> = packet
                .actions
                .iter()
                .filter(|a| a.sync_id > from)
                .cloned()
                .collect();
            let now = self
                .st
                .web
                .cache
                .current(&self.st.store, self.workspace)
                .await
                .ok()?;
            changes::describe(&new, &self.principal, &now, self.cursor)
        };
        Some(if change.is_empty() {
            None
        } else {
            told(&change)
        })
    }
}
