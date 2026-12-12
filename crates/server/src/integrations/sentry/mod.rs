//!
//! Sentry on the server (ADR 0032, section 6): its issue-link component (create or link a Tracklet
//! issue from a Sentry issue), statuses kept in step both ways, and the links shown on issues.
//!
//! - Sentry's requests are checked by `Sentry-App-Signature` over the exact body before anything
//!   in it is read; a team is reachable only when it took the Sentry issue's project (none by
//!   default); not taken and not found answer the same.
//! - Sentry to Tracklet: a delivery only says "look at this Sentry issue"; `apply` reads its
//!   status from Sentry and moves the Tracklet issue made from it.
//! - Tracklet to Sentry: one outgoing row of kind `sentry` per connection; `deliver` resolves or
//!   reopens the linked Sentry issues to match the issue's status now.
//! - Sentry's alert-rule action "Create a Tracklet issue" (TRK-191): its settings are checked when
//!   a rule is saved; when an issue alert fires, `alert` makes one Tracklet issue per Sentry issue
//!   for a team that took the project, the same way as Create, and tells Sentry of it.
//!
//! Owns: `routes` and what the files below share. `request`: what Sentry sent. `issue_link`: create
//! or link (`new_issue`: the issue made once; `links`: their queries). `alert`: the alert-rule action. `apply`: Sentry to Tracklet. `deliver`: Tracklet to
//! Sentry. Tables: `sentry_issue_links`, `webhooks` (kind `sentry`).
//! Not allowed: taking a status, a host or an address from a body.
use crate::api::{self, NewIssue};
use crate::state::AppState;
use crate::throttle::ClientIp;
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use connectors::sentry::{Sentry, is_issue_id, is_slug};
use connectors::{ConnectionRef, ConnectorError, Provider};
use model::*;
use protocol::{Op, ServerMsg};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use sync_server::testkit::system_ctx;
use sync_server::{Store, transaction as tx};
use uuid::Uuid;

mod alert;
mod apply;
mod deliver;
mod issue_link;
mod links;
mod new_issue;
mod request;
mod store;

use alert::alert_settings;
pub use alert::{Skipped, alert};
pub use apply::{apply, connected};
pub(crate) use deliver::deliver;
use issue_link::{create, link};

/// Largest request taken from Sentry.
pub(super) const MAX_BODY: usize = 64 * 1024;
pub(super) const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a call to Sentry may take while Sentry waits for the answer.
pub(super) const ASK_TIMEOUT: Duration = Duration::from_secs(3);
pub(super) const NAME: &str = "sentry";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks/sentry/issue-link/create", post(create))
        .route("/webhooks/sentry/issue-link/link", post(link))
        .route("/webhooks/sentry/alert-rule-action", post(alert_settings))
}

/// A refusal Sentry shows the person: `{message}` with a status.
pub(super) fn say(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

pub(super) fn not_reachable() -> Response {
    say(
        StatusCode::BAD_REQUEST,
        "No such Tracklet issue or team takes this project's issues. An admin chooses the \
         Sentry projects each team takes in Tracklet's Settings, Connections, Sentry.",
    )
}

pub(super) async fn mutate(st: &AppState, ws: Uuid, ops: Vec<Op>) -> anyhow::Result<()> {
    let ctx = system_ctx(ws, connector_actor_id(ws, NAME));
    match st.engine.mutate(&ctx, tx(ops)).await? {
        ServerMsg::Ack { .. } => Ok(()),
        ServerMsg::Nack { error, .. } => anyhow::bail!("refused: {error}"),
        other => anyhow::bail!("unexpected reply {other:?}"),
    }
}
