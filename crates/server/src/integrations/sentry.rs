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
//!
//! Owns: `routes`, `connected`, `apply`, `deliver`. Tables: `sentry_issue_links`, `webhooks` (kind
//! `sentry`).
//! Not allowed: taking a status, a host or an address from a body.
use crate::api::{self, NewIssue};
use crate::state::AppState;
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

/// Largest request taken from Sentry.
const MAX_BODY: usize = 64 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a call to Sentry may take while Sentry waits for the answer.
const ASK_TIMEOUT: Duration = Duration::from_secs(3);
const NAME: &str = "sentry";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks/sentry/issue-link/create", post(create))
        .route("/webhooks/sentry/issue-link/link", post(link))
}

/// A refusal Sentry shows the person: `{message}` with a status.
fn say(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

fn not_reachable() -> Response {
    say(
        StatusCode::BAD_REQUEST,
        "No such Tracklet issue or team takes this project's issues. An admin chooses the \
         Sentry projects each team takes in Tracklet's Settings, Connections, Sentry.",
    )
}

/// One installation, as Tracklet keeps it.
struct Installed {
    id: Uuid,
    ws: Uuid,
    org: String,
    external: String,
    /// The admin who connected it: issues made from Sentry are theirs (Sentry's actor writes
    /// them; a connector's actor is no user).
    by: Uuid,
}

impl Installed {
    fn reference(&self) -> ConnectionRef {
        ConnectionRef::new(Provider::Sentry, self.external.clone())
            .local(self.id)
            .account(self.org.clone())
    }
}

async fn installed(st: &AppState, installation: &str) -> Option<Installed> {
    let row: Option<(Uuid, Uuid, String, Uuid)> = sqlx::query_as(
        "SELECT id, workspace_id, account, created_by FROM connections
         WHERE provider = 'sentry' AND external_id = $1 AND revoked_at IS NULL",
    )
    .bind(installation)
    .fetch_optional(&st.pg)
    .await
    .ok()
    .flatten();
    let (id, ws, org, by) = row?;
    Some(Installed {
        id,
        ws,
        org,
        external: installation.to_string(),
        by,
    })
}

/// The request's JSON, once its signature holds.
// An axum answer, made once per request: boxing it would buy nothing.
#[allow(clippy::result_large_err)]
async fn verified(
    st: &AppState,
    headers: &HeaderMap,
    body: Body,
) -> Result<(Arc<Sentry>, Value), Response> {
    let Some(sentry) = st.integrations.sentry.clone() else {
        return Err(say(
            StatusCode::NOT_FOUND,
            "Sentry is not set up on this Tracklet",
        ));
    };
    let text = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let json_body = text(header::CONTENT_TYPE.as_str())
        .is_some_and(|t| t.split(';').next().map(str::trim) == Some("application/json"));
    if !json_body {
        return Err(say(StatusCode::UNSUPPORTED_MEDIA_TYPE, "JSON only"));
    }
    if text(header::CONTENT_LENGTH.as_str())
        .and_then(|l| l.parse::<usize>().ok())
        .is_some_and(|l| l > MAX_BODY)
    {
        return Err(say(StatusCode::PAYLOAD_TOO_LARGE, "too large"));
    }
    let Some(sent) = text("sentry-app-signature") else {
        return Err(say(StatusCode::UNAUTHORIZED, "not signed"));
    };
    let Some(_slot) = st.webhooks.slot() else {
        return Err(say(StatusCode::SERVICE_UNAVAILABLE, "busy, try again"));
    };
    let bytes = match tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_BODY)).await
    {
        Ok(Ok(b)) => b,
        Ok(Err(_)) => return Err(say(StatusCode::PAYLOAD_TOO_LARGE, "too large")),
        Err(_) => return Err(say(StatusCode::REQUEST_TIMEOUT, "too slow")),
    };
    if !sentry.signs(sent, &bytes) {
        let _ = super::alerts::note(&st.pg, super::alerts::BAD_SIGNATURE).await;
        return Err(say(
            StatusCode::UNAUTHORIZED,
            "the signature does not match",
        ));
    }
    let v = serde_json::from_slice(&bytes).map_err(|_| say(StatusCode::BAD_REQUEST, "not JSON"))?;
    Ok((sentry, v))
}

/// What the component sends, checked: the installation, the Sentry issue and its project.
struct Asked {
    at: Installed,
    issue: String,
    project: String,
    fields: Value,
    actor: String,
}

// An axum answer, made once per request: boxing it would buy nothing.
#[allow(clippy::result_large_err)]
async fn asked(st: &AppState, v: Value) -> Result<Asked, Response> {
    let installation = v["installationId"].as_str().unwrap_or_default();
    let Some(at) = installed(st, installation).await else {
        return Err(say(
            StatusCode::NOT_FOUND,
            "This Sentry organization is not connected to Tracklet.",
        ));
    };
    if !st.webhooks.allow_hook(at.id.as_bytes()) {
        return Err(say(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many requests: try again.",
        ));
    }
    let issue = match &v["issueId"] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    };
    let project = v["project"]["slug"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    if !is_issue_id(&issue) || !is_slug(&project) {
        return Err(say(
            StatusCode::BAD_REQUEST,
            "The Sentry issue is not as expected.",
        ));
    }
    let actor: String = v["actor"]["name"]
        .as_str()
        .unwrap_or("someone")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    Ok(Asked {
        at,
        issue,
        project,
        fields: v["fields"].clone(),
        actor,
    })
}

/// Whether `team` of `ws` took Sentry project `project` (none until an admin chooses).
async fn takes(st: &AppState, ws: Uuid, team: Uuid, project: &str) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM team_resources
                        WHERE workspace_id = $1 AND provider = 'sentry' AND team_id = $2
                          AND EXISTS (SELECT 1 FROM unnest(resources) r WHERE lower(r) = lower($3)))",
    )
    .bind(ws)
    .bind(team)
    .bind(project)
    .fetch_one(&st.pg)
    .await
    .unwrap_or(false)
}

fn field(fields: &Value, name: &str, max: usize) -> String {
    let v = fields[name].as_str().unwrap_or_default();
    v.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The answer Sentry keeps as its link: the issue's address, the team's key and the number.
fn answer(url: String, team_key: &str, number: i64) -> Response {
    Json(json!({
        "webUrl": url,
        "project": team_key,
        "identifier": number.to_string(),
    }))
    .into_response()
}

/// The Sentry issue as Sentry says it is, when it answers in time.
async fn read(sentry: &Sentry, at: &Installed, issue: &str) -> Option<connectors::sentry::Issue> {
    tokio::time::timeout(ASK_TIMEOUT, sentry.issue(&at.reference(), issue))
        .await
        .ok()?
        .ok()
}

async fn create(State(st): State<AppState>, headers: HeaderMap, body: Body) -> Response {
    let (sentry, v) = match verified(&st, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let a = match asked(&st, v).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let actor = connector_actor_id(a.at.ws, NAME);
    let ctx = system_ctx(a.at.ws, actor);
    let Ok(view) = api::view_as(&st, &ctx).await else {
        return say(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tracklet could not be read: try again.",
        );
    };
    let team_key = field(&a.fields, "team", 20);
    let Some(team) = api::resolve_team(&view, &team_key).filter(|_| !team_key.is_empty()) else {
        return not_reachable();
    };
    if !takes(&st, a.at.ws, team, &a.project).await {
        return not_reachable();
    }
    // One issue per Sentry issue, however often Sentry asks: under a lock, the one made before.
    let Ok(mut lock) = st.pg.begin().await else {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    };
    let key = format!("sentry-create:{}:{}", a.at.id, a.issue);
    if sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&key)
        .execute(&mut *lock)
        .await
        .is_err()
    {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    }
    let made: Option<Uuid> = sqlx::query_scalar(
        "SELECT issue_id FROM sentry_issue_links
         WHERE connection_id = $1 AND sentry_issue = $2 AND created",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .fetch_optional(&mut *lock)
    .await
    .ok()
    .flatten();
    let id = match made {
        Some(id) => id,
        None => {
            let link = sentry.issue_url(&a.at.org, &a.issue).unwrap_or_default();
            let title = field(&a.fields, "title", 250);
            let title = if title.is_empty() {
                "Sentry issue".to_string()
            } else {
                title
            };
            let mut description = field(&a.fields, "description", 4000);
            if !description.is_empty() {
                description.push_str("\n\n");
            }
            description.push_str(&format!("From Sentry: {link} (by {})", a.actor));
            let new: NewIssue = match serde_json::from_value(json!({
                "team": team.to_string(), "title": title, "description": description,
            })) {
                Ok(n) => n,
                Err(_) => return say(StatusCode::BAD_REQUEST, "That issue could not be read."),
            };
            let id = match api::create_in(&st, &ctx, &view, new, a.at.by).await {
                Ok(id) => id,
                Err(e) => {
                    tracing::warn!(ws = %a.at.ws, error = %e.1, "an issue from Sentry was refused");
                    return say(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "Tracklet refused this issue.",
                    );
                }
            };
            let kept = sqlx::query(
                "INSERT INTO sentry_issue_links
                     (connection_id, sentry_issue, issue_id, workspace_id, project, created)
                 VALUES ($1, $2, $3, $4, $5, true) ON CONFLICT DO NOTHING",
            )
            .bind(a.at.id)
            .bind(&a.issue)
            .bind(id)
            .bind(a.at.ws)
            .bind(&a.project)
            .execute(&mut *lock)
            .await;
            if kept.is_err() {
                return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
            }
            id
        }
    };
    if lock.commit().await.is_err() {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    }
    finish(&st, &sentry, &a, team, id).await
}

async fn link(State(st): State<AppState>, headers: HeaderMap, body: Body) -> Response {
    let (sentry, v) = match verified(&st, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let a = match asked(&st, v).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let ctx = system_ctx(a.at.ws, connector_actor_id(a.at.ws, NAME));
    let Ok(view) = api::view_as(&st, &ctx).await else {
        return say(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tracklet could not be read: try again.",
        );
    };
    // An identifier only, looked up in this connection's workspace.
    let wanted = field(&a.fields, "issue", 40).to_ascii_uppercase();
    let identifier_like = wanted.split_once('-').is_some_and(|(k, n)| {
        !k.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
    });
    let Some(row) = identifier_like
        .then(|| api::resolve_issue(&view, &wanted))
        .flatten()
    else {
        return not_reachable();
    };
    let Some(team) = row.id_field("team_id") else {
        return not_reachable();
    };
    if !takes(&st, a.at.ws, team, &a.project).await {
        return not_reachable();
    }
    let kept = sqlx::query(
        "INSERT INTO sentry_issue_links
             (connection_id, sentry_issue, issue_id, workspace_id, project, created)
         VALUES ($1, $2, $3, $4, $5, false) ON CONFLICT DO NOTHING",
    )
    .bind(a.at.id)
    .bind(&a.issue)
    .bind(row.id)
    .bind(a.at.ws)
    .bind(&a.project)
    .execute(&st.pg)
    .await;
    if kept.is_err() {
        return say(StatusCode::SERVICE_UNAVAILABLE, "Try again.");
    }
    finish(&st, &sentry, &a, team, row.id).await
}

/// The link on the issue, then the answer Sentry keeps.
async fn finish(st: &AppState, sentry: &Sentry, a: &Asked, team: Uuid, id: Uuid) -> Response {
    let seen = read(sentry, &a.at, &a.issue).await;
    let shown = Shown {
        short_id: seen.as_ref().map_or(String::new(), |s| s.short_id.clone()),
        title: seen.as_ref().map_or(String::new(), |s| s.title.clone()),
        resolved: seen.as_ref().is_some_and(|s| s.status == "resolved"),
    };
    if let Err(e) = write_link(st, sentry, &a.at, &a.issue, &a.project, team, id, &shown).await {
        tracing::warn!(ws = %a.at.ws, error = %e, "the Sentry link was not written");
    }
    let Ok(Some(team_row)) = st.store.get(a.at.ws, ModelKind::Team, team).await else {
        return not_reachable();
    };
    let Ok(Some(issue)) = st.store.get(a.at.ws, ModelKind::Issue, id).await else {
        return not_reachable();
    };
    let key = team_row.str("key").to_string();
    let url = crate::integrations::slack::page(
        st,
        a.at.ws,
        &format!("issue/{key}-{}", issue.int("number")),
    )
    .await;
    answer(url, &key, issue.int("number"))
}

struct Shown {
    short_id: String,
    title: String,
    resolved: bool,
}

/// The `ExternalLink` row of a Sentry issue on issue `id`, written as Sentry's actor.
#[allow(clippy::too_many_arguments)]
async fn write_link(
    st: &AppState,
    sentry: &Sentry,
    at: &Installed,
    issue: &str,
    project: &str,
    team: Uuid,
    id: Uuid,
    shown: &Shown,
) -> anyhow::Result<()> {
    let url = sentry
        .issue_url(&at.org, issue)
        .ok_or_else(|| anyhow::anyhow!("no address"))?;
    if !is_external_url(&url) {
        anyhow::bail!("Sentry's address cannot be shown");
    }
    let source = external_source_id(at.ws, NAME, project, EXTERNAL_ISSUE, issue);
    let link_id = external_link_id(id, source);
    let now = st.engine.clock.now_ms();
    let state = if shown.resolved { GIT_CLOSED } else { GIT_OPEN };
    let existing = st
        .store
        .get(at.ws, ModelKind::ExternalLink, link_id)
        .await?;
    let title: String = shown.title.chars().take(MAX_GIT_TITLE).collect();
    let reference: String = shown.short_id.chars().take(MAX_GIT_REFERENCE).collect();
    let op = match existing {
        Some(_) => {
            let mut fields = Fields::new();
            fields.insert("state".into(), model::Value::Int(state));
            if !title.is_empty() {
                fields.insert("title".into(), model::Value::Str(title));
            }
            fields.insert("source_updated_at".into(), model::Value::Int(now));
            Op::Update {
                model: ModelKind::ExternalLink,
                id: link_id,
                fields,
            }
        }
        None => Op::Insert {
            model: ModelKind::ExternalLink,
            id: link_id,
            fields: ExternalLink {
                id: link_id,
                team_id: team,
                issue_id: id,
                source_id: source,
                provider: NAME.into(),
                kind: EXTERNAL_ISSUE,
                repo: project.to_string(),
                number: issue.parse().unwrap_or(0),
                reference,
                title,
                url,
                state,
                closing: false,
                created_at: now,
                source_updated_at: now,
            }
            .to_fields(),
        },
    };
    mutate(st, at.ws, vec![op]).await
}

async fn mutate(st: &AppState, ws: Uuid, ops: Vec<Op>) -> anyhow::Result<()> {
    let ctx = system_ctx(ws, connector_actor_id(ws, NAME));
    match st.engine.mutate(&ctx, tx(ops)).await? {
        ServerMsg::Ack { .. } => Ok(()),
        ServerMsg::Nack { error, .. } => anyhow::bail!("refused: {error}"),
        other => anyhow::bail!("unexpected reply {other:?}"),
    }
}

/// After a Sentry installation is kept: the row that tells Sentry of statuses, seen with the
/// eyes of the admin who connected.
pub async fn connected(st: &AppState, ws: Uuid, connection: Uuid, admin: Uuid) -> sqlx::Result<()> {
    let cursor = st.store.last_sync_id(ws).await.unwrap_or(0);
    sqlx::query("DELETE FROM webhooks WHERE connection_id = $1 AND kind = 'sentry'")
        .bind(connection)
        .execute(&st.pg)
        .await?;
    sqlx::query(
        "INSERT INTO webhooks
             (id, workspace_id, url, events, secret_salt, created_by, created_at, cursor, kind,
              actions, changed, connection_id)
         VALUES ($1, $2, '', '{issue}', '', $3, $4, $5, 'sentry', '{create,update}', '{state_id}',
                 $6)",
    )
    .bind(Uuid::now_v7())
    .bind(ws)
    .bind(admin)
    .bind(st.engine.clock.now_ms())
    .bind(cursor)
    .bind(connection)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// The kind of the workflow state an issue is in.
async fn state_kind(st: &AppState, ws: Uuid, issue: &model::Row) -> Option<i64> {
    let state = st
        .store
        .get(ws, ModelKind::WorkflowState, issue.id_field("state_id")?)
        .await
        .ok()??;
    Some(state.int("kind"))
}

/// The first state of `kind` of `team`, by position.
async fn first_state(st: &AppState, ws: Uuid, team: Uuid, kind: i64) -> Option<Uuid> {
    let states = st
        .store
        .by_index(ws, ModelKind::WorkflowState, "team_id", team)
        .await
        .ok()?;
    states
        .iter()
        .filter(|s| s.int("kind") == kind)
        .min_by(|a, b| a.str("position").cmp(b.str("position")))
        .map(|s| s.id)
}

/// A Sentry delivery of connection `connection`: the Sentry issue it names is read again, and the
/// Tracklet issue made from it follows its status. Answers whether anything was written.
pub async fn apply(st: &AppState, connection: Uuid, body: &[u8]) -> anyhow::Result<bool> {
    let Some(sentry) = st.integrations.sentry.clone() else {
        anyhow::bail!("this server has no Sentry integration");
    };
    let v: Value = serde_json::from_slice(body)?;
    let issue = match &v["data"]["issue"]["id"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return Ok(false),
    };
    if !is_issue_id(&issue) {
        return Ok(false);
    }
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT workspace_id, account, external_id FROM connections
         WHERE id = $1 AND provider = 'sentry' AND revoked_at IS NULL",
    )
    .bind(connection)
    .fetch_optional(&st.pg)
    .await?;
    let Some((ws, org, external)) = row else {
        return Ok(false);
    };
    let linked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sentry_issue_links
                        WHERE connection_id = $1 AND sentry_issue = $2)",
    )
    .bind(connection)
    .bind(&issue)
    .fetch_one(&st.pg)
    .await?;
    if !linked {
        return Ok(false);
    }
    let at = Installed {
        id: connection,
        ws,
        org,
        external,
        by: Uuid::nil(),
    };
    // Sentry's word now, never the delivery's.
    let seen = sentry.issue(&at.reference(), &issue).await?;
    let links: Vec<(Uuid, String, bool, bool)> = sqlx::query_as(
        "SELECT issue_id, project, created,
                COALESCE(told_at > now() - interval '10 minutes', false) AND told IS NOT NULL
                    AND told = $3
         FROM sentry_issue_links
         WHERE connection_id = $1 AND sentry_issue = $2",
    )
    .bind(connection)
    .bind(&issue)
    .bind(&seen.status)
    .fetch_all(&st.pg)
    .await?;
    let mut wrote = false;
    for (id, project, created, echo) in links {
        let Ok(Some(row)) = st.store.get(ws, ModelKind::Issue, id).await else {
            continue;
        };
        let Some(team) = row.id_field("team_id") else {
            continue;
        };
        let shown = Shown {
            short_id: seen.short_id.clone(),
            title: seen.title.clone(),
            resolved: seen.status == "resolved",
        };
        write_link(st, &sentry, &at, &issue, &project, team, id, &shown).await?;
        // Only an issue made from Sentry follows Sentry's status (ADR 0032, review H1), and not
        // when Sentry only says back what Tracklet just told it.
        if !created || echo {
            continue;
        }
        let kind = state_kind(st, ws, &row).await;
        let target = match (seen.status.as_str(), kind) {
            ("resolved", Some(k)) if k != STATE_DONE && k != STATE_CANCELED => {
                first_state(st, ws, team, STATE_DONE).await
            }
            ("unresolved", Some(STATE_DONE)) => first_state(st, ws, team, STATE_TODO).await,
            _ => None,
        };
        if let Some(state) = target {
            let mut fields = Fields::new();
            fields.insert("state_id".into(), model::Value::Id(state));
            mutate(
                st,
                ws,
                vec![Op::Update {
                    model: ModelKind::Issue,
                    id,
                    fields,
                }],
            )
            .await?;
            // Tracklet now follows Sentry: what it told Sentry before is no echo any more.
            sqlx::query(
                "UPDATE sentry_issue_links SET told = NULL, told_at = NULL
                 WHERE connection_id = $1 AND sentry_issue = $2",
            )
            .bind(connection)
            .bind(&issue)
            .execute(&st.pg)
            .await?;
            wrote = true;
        }
    }
    Ok(wrote)
}

/// One queued status change of a Tracklet issue, told to the Sentry issues linked to it: resolved
/// when it is done, unresolved when it is open again and Sentry has it resolved.
pub(crate) async fn deliver(
    st: &AppState,
    ws: Uuid,
    connection: Option<Uuid>,
    body: &Value,
) -> Result<u16, String> {
    let sentry = st
        .integrations
        .sentry
        .clone()
        .ok_or("this server has no Sentry integration")?;
    let connection = connection.ok_or("no connection")?;
    let issue = body["issue"]
        .as_str()
        .and_then(|i| Uuid::parse_str(i).ok())
        .ok_or("no issue")?;
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT account, external_id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'sentry' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    let (org, external) = row.ok_or("Sentry is no longer connected")?;
    let linked: Vec<(String, String)> = sqlx::query_as(
        "SELECT sentry_issue, project FROM sentry_issue_links
         WHERE connection_id = $1 AND issue_id = $2",
    )
    .bind(connection)
    .bind(issue)
    .fetch_all(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    if linked.is_empty() {
        return Ok(204);
    }
    let Ok(Some(row)) = st.store.get(ws, ModelKind::Issue, issue).await else {
        return Ok(204);
    };
    let Some(kind) = state_kind(st, ws, &row).await else {
        return Ok(204);
    };
    let team = row.id_field("team_id").ok_or("no team")?;
    let at = Installed {
        id: connection,
        ws,
        org,
        external,
        by: Uuid::nil(),
    };
    let c = at.reference();
    let failed = |e: ConnectorError| match e {
        ConnectorError::Revoked => "Sentry refused the installation's token".to_string(),
        ConnectorError::RateLimited(_) => "Sentry asked to wait".to_string(),
        _ => "Sentry did not take it".to_string(),
    };
    for (sentry_issue, project) in linked {
        let now = match sentry.issue(&c, &sentry_issue).await {
            Ok(i) => i,
            Err(ConnectorError::NotFound) => continue,
            Err(e) => return Err(failed(e)),
        };
        let want = match (kind, now.status.as_str()) {
            (STATE_DONE, s) if s != "resolved" => Some("resolved"),
            (k, "resolved") if k != STATE_DONE && k != STATE_CANCELED => Some("unresolved"),
            _ => None,
        };
        let Some(want) = want else { continue };
        sentry
            .set_status(&c, &sentry_issue, want)
            .await
            .map_err(failed)?;
        let _ = sqlx::query(
            "UPDATE sentry_issue_links SET told = $3, told_at = now()
             WHERE connection_id = $1 AND sentry_issue = $2",
        )
        .bind(connection)
        .bind(&sentry_issue)
        .bind(want)
        .execute(&st.pg)
        .await;
        let shown = Shown {
            short_id: now.short_id.clone(),
            title: now.title.clone(),
            resolved: want == "resolved",
        };
        if let Err(e) = write_link(
            st,
            &sentry,
            &at,
            &sentry_issue,
            &project,
            team,
            issue,
            &shown,
        )
        .await
        {
            tracing::warn!(%ws, error = %e, "the Sentry link was not brought up to date");
        }
    }
    Ok(200)
}
