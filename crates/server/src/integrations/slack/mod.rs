//! Slack on the server (ADR 0032): its three request addresses (events, `/tracklet`, forms and
//! the message shortcut), linking a person by Sign in with Slack, a team's channels and a
//! person's own notifications.
//!
//! Every request is checked before anything in it is read: content type, size, the signature over
//! the exact bytes and its time, then recorded so that it is taken once. Once the signature
//! holds, Slack is answered `200` whatever happens next (Slack turns off apps whose requests
//! fail). What takes longer than Slack's three seconds is done after the answer by a bounded task.
//!
//! Owns: `routes`, `browser_routes`, `prune`. Parts: `requests` (what each request does), `link`
//! (people), `say` (what is written to Slack, and read from it), `notify` (channels and direct
//! messages). Tables: `slack_requests`, `chat_identities`, `chat_prefs` (through `notify`).
//! Not allowed: acting for a Slack user who is not linked, or with rights they do not have now;
//! sending Slack's tokens or texts to a log.
pub(crate) mod link;
pub mod notify;
mod requests;
pub(crate) mod say;

use crate::state::AppState;
use axum::{
    Router,
    body::{Body, Bytes},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use connectors::{ConnectionRef, Provider, slack::Slack};
use sha2::{Digest, Sha256};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::Semaphore;
use uuid::Uuid;

/// Largest request taken (a form's state can be large; Slack's events are small).
const MAX_BODY: usize = 256 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a request's record is kept: longer than the five minutes a signature is good for.
const KEPT_MINUTES: i32 = 15;
/// Work done after the answer at once, at most; more is dropped.
const TASKS: usize = 16;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks/slack/events", post(requests::events))
        .route("/webhooks/slack/commands", post(requests::command))
        .route("/webhooks/slack/interactions", post(requests::interaction))
}

pub fn browser_routes() -> Router<AppState> {
    Router::new().route(
        "/api/web/integrations/slack/identity/callback",
        get(link::callback),
    )
}

/// A Slack workspace connected to a Tracklet workspace.
#[derive(Clone, Debug)]
pub(crate) struct Linked {
    pub id: Uuid,
    pub ws: Uuid,
    pub team: String,
}

impl Linked {
    pub fn reference(&self) -> ConnectionRef {
        ConnectionRef::new(Provider::Slack, self.team.clone()).local(self.id)
    }
}

/// A refusal before the signature held: the only errors Slack is ever answered.
fn refuse(status: StatusCode, why: &str) -> Response {
    (status, why.to_string()).into_response()
}

/// `200` with nothing to say.
pub(crate) fn fine() -> Response {
    StatusCode::OK.into_response()
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The request's bytes, once its content type, size, signature and freshness hold and it was
/// not taken before. `form`: a form (commands, interactions) rather than JSON (events).
// An axum answer, made once per request: boxing it would buy nothing.
#[allow(clippy::result_large_err)]
pub(crate) async fn verified(
    st: &AppState,
    address: &str,
    headers: &HeaderMap,
    body: Body,
    form: bool,
) -> Result<(Arc<Slack>, Bytes), Response> {
    let (Some(slack), Some(secret)) = (
        st.integrations.slack.clone(),
        st.integrations.slack_signing.clone(),
    ) else {
        return Err(refuse(StatusCode::NOT_FOUND, "Slack is not set up here"));
    };
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let wanted = if form {
        "application/x-www-form-urlencoded"
    } else {
        "application/json"
    };
    let kind = text(header::CONTENT_TYPE.as_str())
        .and_then(|t| t.split(';').next())
        .map(str::trim);
    if kind != Some(wanted) {
        return Err(refuse(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unexpected content type",
        ));
    }
    let declared = text(header::CONTENT_LENGTH.as_str()).and_then(|l| l.parse::<usize>().ok());
    if declared.is_some_and(|l| l > MAX_BODY) {
        return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large"));
    }
    let Some(mut slot) = st.webhooks.slot(Some(address)) else {
        return Err(refuse(StatusCode::SERVICE_UNAVAILABLE, "busy"));
    };
    let bytes = match tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_BODY)).await
    {
        Ok(Ok(b)) => b,
        Ok(Err(_)) => return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large")),
        Err(_) => return Err(refuse(StatusCode::REQUEST_TIMEOUT, "too slow")),
    };
    let signature = text("x-slack-signature");
    if let Err(e) = connectors::slack::sign::verify(
        secret.expose(),
        text("x-slack-request-timestamp"),
        signature,
        &bytes,
        now_secs(),
    ) {
        // A wrong secret or a stranger: the operator hears of it (once a minute at most).
        let _ = super::alerts::note(&st.pg, super::alerts::BAD_SIGNATURE).await;
        return Err(refuse(StatusCode::UNAUTHORIZED, &e.to_string()));
    }
    slot.proven();
    // Taken once: a signature seen before is a replay.
    let key = format!("sig:{}", signature.unwrap_or_default());
    if !first_time(st, &key).await {
        return Err(refuse(
            StatusCode::UNAUTHORIZED,
            "this request was taken already",
        ));
    }
    Ok((slack, bytes))
}

/// Record `key`; false when it was recorded before, or could not be recorded.
pub(crate) async fn first_time(st: &AppState, key: &str) -> bool {
    let hash = Sha256::digest(key.as_bytes()).to_vec();
    match sqlx::query("INSERT INTO slack_requests (key_hash) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(hash)
        .execute(&st.pg)
        .await
    {
        Ok(done) => done.rows_affected() == 1,
        Err(e) => {
            tracing::warn!(error = %e, "a Slack request could not be recorded");
            false
        }
    }
}

/// Forget records older than any signature still good.
pub async fn prune(pg: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM slack_requests WHERE seen_at < now() - make_interval(mins => $1)")
        .bind(KEPT_MINUTES)
        .execute(pg)
        .await?;
    Ok(())
}

/// The live connection of Slack workspace `team`, within its allowance of requests.
pub(crate) async fn connection(st: &AppState, team: &str) -> Option<Linked> {
    let found = connection_unlimited(st, team).await?;
    // Slack's senders are many customers': each connection has its own allowance.
    if !st.webhooks.allow_hook(found.id.as_bytes()) {
        tracing::warn!(connection = %found.id, "too many Slack requests: dropped");
        return None;
    }
    Some(found)
}

/// The same, whatever its allowance: for what must never be dropped (an uninstall).
pub(crate) async fn connection_unlimited(st: &AppState, team: &str) -> Option<Linked> {
    if !connectors::slack::is_slack_id(team) {
        return None;
    }
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, workspace_id FROM connections
         WHERE provider = 'slack' AND external_id = $1 AND revoked_at IS NULL",
    )
    .bind(team)
    .fetch_optional(&st.pg)
    .await
    .ok()
    .flatten();
    let (id, ws) = row?;
    Some(Linked {
        id,
        ws,
        team: team.to_string(),
    })
}

/// The address of a workspace's page `page` (`settings/notifications`).
pub(crate) async fn page(st: &AppState, ws: Uuid, page: &str) -> String {
    let slug: Option<String> =
        sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
            .bind(ws)
            .fetch_optional(&st.pg)
            .await
            .ok()
            .flatten();
    match slug {
        Some(slug) => format!("{}/app/{slug}/{page}", st.cfg.public_url),
        None => st.cfg.public_url.clone(),
    }
}

/// Do `work` after the answer, when there is room; otherwise drop it.
pub(crate) fn later(work: impl Future<Output = ()> + Send + 'static) {
    static ROOM: OnceLock<Arc<Semaphore>> = OnceLock::new();
    let room = ROOM.get_or_init(|| Arc::new(Semaphore::new(TASKS))).clone();
    match room.try_acquire_owned() {
        Ok(permit) => {
            tokio::spawn(async move {
                let _permit = permit;
                if tokio::time::timeout(Duration::from_secs(60), work)
                    .await
                    .is_err()
                {
                    tracing::warn!("a Slack task ran out of time");
                }
            });
        }
        Err(_) => tracing::warn!("too much Slack work at once: some dropped"),
    }
}
