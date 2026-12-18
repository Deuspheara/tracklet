//! The API of the browser app, under `/api/web` (ADR 0021).
//!
//! Separate from the public `/api/v1` that agents use: it signs in with a cookie, answers no
//! cross-origin request, serves what screens need in the shape they need it, and describes itself
//! as OpenAPI, from which the app's TypeScript client is generated.
//!
//! Layout: `workspace` is the request context every feature builds on (who, what they may read,
//! how they write), on top of `cache` (the read model); `etag` answers "not modified" for what a
//! client already holds. Each feature is a module with its types,
//! handlers and `routes`: `session`, `devices`, `changes` (what changed after a point, which
//! `events` also says as it happens), `push`, `directory`, `shell` (what the app's frame counts),
//! `issues`, `inbox`, `projects`, `cycles`, `automations`, `archive`, `activity`, `text`, `events`,
//! `files`, `teams`, `previews` (link previews), `errors` (where the page reports its errors). Screens without rules of their own use `records` (rows of any kind), and
//! `bridge` offers the existing administration routes to the cookie, and `client` turns away
//! installed apps older than the server still answers. Features do not import each other, except for what others show of an issue (its
//! types and `issues::present`) and for `shell`, which asks others for their counts. `rich` is the
//! form of rich text on the wire.
//! Writes go through the sync engine, so the desktop app sees them like any other change.
//! Owns: `router`, `openapi_json`, `WebState`.
mod account;
mod activity;
mod archive;
mod automations;
mod billing;
mod billing_team;
mod blocked;
mod bridge;
mod cache;
mod changes;
mod client;
mod common;
mod connected_apps;
mod cycles;
mod devices;
mod directory;
mod errors;
mod etag;
mod events;
mod files;
mod inbox;
pub mod issues;
pub(crate) mod journal;
mod moderation;
mod previews;
mod projects;
mod push;
pub mod records;
mod recurring;
mod retry;
mod review;
mod rich;
mod session;
mod shell;
mod teams;
mod text;
mod usage;
mod workspace;

/// The copy of a workspace the public API reads from too.
pub(crate) use cache::{Entry, Key, Snapshot};
/// The browser session, for the few pages a provider sends the browser to.
pub(crate) use session::WebAuth;
/// A workspace as one caller reads it, for a chart preview in the public API.
pub(crate) use workspace::Workspace;

use crate::state::AppState;
use axum::{
    Router,
    http::{HeaderValue, header},
    middleware,
    response::Response,
};
use std::sync::Arc;
use sync_server::{PgStore, StoreResult};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

/// What the web API keeps between requests.
pub struct WebState {
    cache: cache::ReadCache,
    closing: events::Closing,
}

impl WebState {
    /// Keeping copies of workspaces in at most `cache_bytes` of memory.
    pub fn new(cache_bytes: usize) -> WebState {
        WebState {
            cache: cache::ReadCache::new(cache_bytes),
            closing: Default::default(),
        }
    }

    /// How many workspaces are held in memory, and how much of it their rows take.
    pub fn cached(&self) -> (usize, usize) {
        self.cache.usage()
    }

    /// The workspace as of now: everything committed before this call is in it.
    pub(crate) async fn current(
        &self,
        store: &PgStore,
        ws: uuid::Uuid,
    ) -> StoreResult<Arc<Snapshot>> {
        self.cache.current(store, ws).await
    }

    /// Drop this replica's copy of `ws`: it is being deleted.
    pub fn forget(&self, ws: uuid::Uuid) {
        self.cache.forget(ws);
    }

    /// End the open event streams, which would otherwise hold up a graceful shutdown.
    pub fn close_streams(&self) {
        self.closing.close();
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Tracklet web API",
        version = "1",
        description = "The API of the Tracklet browser app."
    ),
    // Sent over the event stream, so no operation names it.
    components(schemas(events::PresenceEvent, events::ReadyEvent))
)]
struct Doc;

fn api() -> OpenApiRouter<AppState> {
    let features = OpenApiRouter::new()
        .merge(session::routes())
        .merge(account::routes())
        .merge(billing::routes())
        .merge(billing_team::routes())
        .merge(errors::routes())
        .merge(shell::routes())
        .merge(usage::routes())
        .merge(devices::routes())
        .merge(connected_apps::routes())
        .merge(push::routes())
        .merge(directory::routes())
        .merge(issues::routes())
        .merge(inbox::routes())
        .merge(projects::routes())
        .merge(cycles::routes())
        .merge(archive::routes())
        .merge(automations::routes())
        .merge(recurring::routes())
        .merge(activity::routes())
        .merge(journal::routes())
        .merge(review::routes())
        .merge(text::routes())
        .merge(changes::routes())
        .merge(events::routes())
        .merge(files::routes())
        .merge(previews::routes())
        .merge(records::routes())
        .merge(teams::routes())
        .merge(moderation::routes());
    OpenApiRouter::with_openapi(Doc::openapi()).nest("/api/web", features)
}

pub fn router(st: AppState) -> Router<AppState> {
    let (router, _) = api().split_for_parts();
    router
        .merge(bridge::routes(st.clone()))
        .layer(middleware::from_fn(workspace::annotate))
        .layer(middleware::from_fn_with_state(st, client::check))
        .layer(middleware::map_response(never_stored))
}

/// Load the `count` workspaces changed last, so that their first reads after a start do not wait
/// for a whole load. The one changed last is loaded last, and so is kept if not all fit.
pub async fn warm(st: AppState, count: usize) {
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    let workspaces = match st.store.recently_changed(count).await {
        Ok(workspaces) => workspaces,
        Err(e) => return tracing::warn!(?e, "finding the workspaces to load at start failed"),
    };
    for ws in workspaces.into_iter().rev() {
        if let Err(e) = st.web.cache.current(&st.store, ws).await {
            tracing::warn!(?e, %ws, "loading a workspace at start failed");
        }
    }
    let (workspaces, bytes) = st.web.cached();
    tracing::info!(workspaces, bytes, "workspaces loaded at start");
}

/// The OpenAPI description, as committed in `apps/web/openapi.json`.
pub fn openapi_json() -> String {
    let mut json = api()
        .to_openapi()
        .to_pretty_json()
        .expect("the description serialises");
    json.push('\n');
    json
}

/// Answers hold one person's data: nothing between the server and the page may keep them.
async fn never_stored(mut response: Response) -> Response {
    response
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}
