//! Notifications to Slack (ADR 0032, section 5).
//!
//! - **A team's channels:** each channel a team chose is a webhook row of kind `chat` (the
//!   outgoing pipeline queues its events with its admin's eyes); `deliver` posts one, after
//!   reading the issue again and checking the channel is still open to post to.
//! - **A person's own:** what lands in a linked person's inbox is sent to them as a message from
//!   the app, the way phones are pushed: the same pending notifications, each once by a cursor kept
//!   with the link, the kinds they chose (`chat_prefs`).
//!
//! Owns: `run`, `deliver`, `news` and `routes_changed` (Teams' too), `kinds`, `set_kinds`. Tables: `chat_identities`,
//! `chat_prefs`, `webhooks` (kind `chat`).
//! Not allowed: posting to a channel shared with another organisation, or a comment's text.
use super::requests::shown;
use super::say;
use crate::notify_mail::{self, Pending};
use crate::push::ALL_KINDS;
use crate::state::AppState;
use connectors::{ConnectionRef, ConnectorError, Provider};
use model::ModelKind;
use serde_json::Value;
use sync_server::Store;
use uuid::Uuid;

/// Time to read something on screen before Slack is told of it.
const SETTLE: i64 = 5_000;
/// What is older than this is no longer news.
const STALE: i64 = 24 * 60 * 60_000;
/// The most sent to one person in one run.
const AT_ONCE: usize = 5;
/// The provider these rows are about.
const SLACK: &str = "slack";

/// The kinds `user` has sent to Slack in `ws`: all, until they choose.
pub async fn kinds(st: &AppState, ws: Uuid, user: Uuid) -> sqlx::Result<i64> {
    let chosen: Option<i64> = sqlx::query_scalar(
        "SELECT kinds FROM chat_prefs WHERE workspace_id = $1 AND user_id = $2 AND provider = $3",
    )
    .bind(ws)
    .bind(user)
    .bind(SLACK)
    .fetch_optional(&st.pg)
    .await?;
    Ok(chosen.unwrap_or(ALL_KINDS))
}

pub async fn set_kinds(st: &AppState, ws: Uuid, user: Uuid, kinds: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO chat_prefs (workspace_id, user_id, provider, kinds) VALUES ($1, $2, $3, $4)
         ON CONFLICT (workspace_id, user_id, provider) DO UPDATE SET kinds = EXCLUDED.kinds",
    )
    .bind(ws)
    .bind(user)
    .bind(SLACK)
    .bind(kinds)
    .execute(&st.pg)
    .await?;
    Ok(())
}

struct Identity {
    connection: Uuid,
    team: String,
    user: String,
    account: Uuid,
    upto: i64,
}

/// Send what is new in the inboxes of `ws`'s linked people at `now` (ms); answers how many
/// messages Slack took.
pub async fn run(st: &AppState, ws: Uuid, now: i64) -> anyhow::Result<usize> {
    let Some(slack) = st.integrations.slack.clone() else {
        return Ok(0);
    };
    let rows: Vec<(Uuid, String, String, Uuid, i64)> = sqlx::query_as(
        "SELECT i.connection_id, c.external_id, i.external_user, i.account_id, i.upto
         FROM chat_identities i
         JOIN connections c ON c.id = i.connection_id AND c.revoked_at IS NULL
                            AND c.provider = 'slack' AND c.workspace_id = $1
         JOIN workspace_members m ON m.workspace_id = $1 AND m.account_id = i.account_id
                                  AND holds_role($1, i.account_id)
         WHERE i.workspace_id = $1",
    )
    .bind(ws)
    .fetch_all(&st.pg)
    .await?;
    if rows.is_empty() {
        return Ok(0);
    }
    let slug: Option<String> =
        sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
            .bind(ws)
            .fetch_optional(&st.pg)
            .await?;
    let mut sent = 0;
    for (connection, team, user, account, upto) in rows {
        let who = Identity {
            connection,
            team,
            user,
            account,
            upto,
        };
        sent += tell(st, &slack, ws, slug.as_deref(), &who, now).await?;
    }
    Ok(sent)
}

fn message(st: &AppState, p: &Pending, slug: Option<&str>) -> Value {
    let url = match slug {
        Some(slug) => format!("{}/app/{slug}/issue/{}", st.cfg.public_url, p.identifier),
        None => p.entry.url.clone(),
    };
    // What a push says: the title and what happened, never a comment's text.
    serde_json::json!({
        "text": say::escape(&format!("{}: {}", p.entry.title, p.entry.detail)),
        "blocks": [
            { "type": "section", "text": say::plain(&p.entry.title) },
            { "type": "context", "elements": [say::plain(&p.entry.detail)] },
            { "type": "actions", "elements": [{
                "type": "button", "text": say::plain("Open in Tracklet"), "url": url,
                "action_id": "open",
            }]},
        ],
    })
}

async fn tell(
    st: &AppState,
    slack: &connectors::slack::Slack,
    ws: Uuid,
    slug: Option<&str>,
    who: &Identity,
    now: i64,
) -> anyhow::Result<usize> {
    let since = who.upto.max(now.saturating_sub(STALE));
    if !notify_mail::has_new(st, ws, who.account, since, now - SETTLE).await? {
        return Ok(0);
    }
    let wanted = kinds(st, ws, who.account).await?;
    let pending = notify_mail::pending(st, ws, who.account, ALL_KINDS, i64::MIN).await?;
    let due: Vec<&Pending> = pending
        .iter()
        .filter(|p| p.created_at > since && p.created_at <= now - SETTLE)
        .collect();
    let Some(newest) = due.last().map(|p| p.created_at) else {
        return Ok(0);
    };
    let chosen: Vec<&&Pending> = due.iter().filter(|p| p.wanted(wanted)).collect();
    let skipped = chosen.len().saturating_sub(AT_ONCE);
    let c = ConnectionRef::new(Provider::Slack, who.team.clone()).local(who.connection);
    let mut reached = Some(newest);
    let mut sent = 0;
    let mut last_ok = None;
    for p in chosen.into_iter().skip(skipped) {
        match slack.post(&c, &who.user, message(st, p, slug)).await {
            Ok(()) => {
                sent += 1;
                last_ok = Some(p.created_at);
            }
            // The person cannot be written to: nothing to try again.
            Err(ConnectorError::NotFound) => last_ok = Some(p.created_at),
            Err(e) => {
                tracing::warn!(connection = %who.connection, error = %e, "a Slack message was not sent");
                reached = last_ok;
                break;
            }
        }
    }
    if let Some(upto) = reached {
        sqlx::query(
            "UPDATE chat_identities SET upto = $3 WHERE connection_id = $1 AND external_user = $2",
        )
        .bind(who.connection)
        .bind(&who.user)
        .bind(upto)
        .execute(&st.pg)
        .await?;
    }
    Ok(sent)
}

/// Keep `team`'s channel rows of chat product `provider` (Slack, Teams) in step with the
/// channels it chose there (`ids`), queued from now on with the eyes of `admin`. The rows of
/// another product are left as they are.
pub(crate) async fn routes_changed(
    st: &AppState,
    ws: Uuid,
    provider: &str,
    team: Uuid,
    ids: &[String],
    admin: Uuid,
) -> sqlx::Result<()> {
    // The workspace's live connection of that product (one at most: see `connect`).
    let connection: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM connections
         WHERE workspace_id = $1 AND provider = $2 AND revoked_at IS NULL
         ORDER BY created_at LIMIT 1",
    )
    .bind(ws)
    .bind(provider)
    .fetch_optional(&st.pg)
    .await?;
    // Read before the transaction: asking the pool for a second connection while holding one
    // can leave everyone waiting.
    let cursor = st.store.last_sync_id(ws).await;
    let cursor = cursor.map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    let mut tx = st.pg.begin().await?;
    sqlx::query(
        "DELETE FROM webhooks
         WHERE workspace_id = $1 AND kind = 'chat' AND team_id = $2
           AND connection_id IN (SELECT id FROM connections
                                 WHERE workspace_id = $1 AND provider = $3)",
    )
    .bind(ws)
    .bind(team)
    .bind(provider)
    .execute(&mut *tx)
    .await?;
    if let Some(connection) = connection {
        let now = st.engine.clock.now_ms();
        for id in ids {
            sqlx::query(
                "INSERT INTO webhooks
                     (id, workspace_id, url, events, secret_salt, created_by, created_at, cursor,
                      kind, team_id, actions, changed, connection_id)
                 VALUES ($1, $2, $3, '{issue}', '', $4, $5, $6, 'chat', $7,
                         '{create,update}', '{state_id}', $8)",
            )
            .bind(Uuid::now_v7())
            .bind(ws)
            .bind(id)
            .bind(admin)
            .bind(now)
            .bind(cursor)
            .bind(team)
            .bind(connection)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Post one queued delivery of a `chat` row to its channel: `Ok(status)` like an address's answer
/// (2xx taken), `Err` why not.
pub(crate) async fn deliver(
    st: &AppState,
    ws: Uuid,
    connection: Option<Uuid>,
    team_id: Option<Uuid>,
    channel: &str,
    body: &Value,
) -> Result<u16, String> {
    let slack = st
        .integrations
        .slack
        .clone()
        .ok_or("this server has no Slack app")?;
    let connection = connection.ok_or("no connection")?;
    let team: Option<String> = sqlx::query_scalar(
        "SELECT external_id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'slack' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    let team = team.ok_or("Slack is no longer connected")?;
    let c = ConnectionRef::new(Provider::Slack, team).local(connection);
    let Some((issue, lead)) = news(st, ws, team_id, body).await? else {
        return Ok(204);
    };
    match slack.open_channel(&c, channel).await {
        Ok(true) => {}
        Ok(false) => return Err("the channel is gone, private or shared".into()),
        Err(e) => return Err(slack_error(&e)),
    }
    match slack
        .post(&c, channel, say::issue_message(&issue, Some(&lead)))
        .await
    {
        Ok(()) => Ok(200),
        Err(e) => Err(slack_error(&e)),
    }
}

/// What a queued delivery of a `chat` row tells of, read again now: the issue as shown and what
/// happened to it ("Ada created", "Ada moved it to Done"). `None`: nothing to tell any more (the
/// issue is gone, or moved to another team than the row's).
pub(crate) async fn news(
    st: &AppState,
    ws: Uuid,
    team_id: Option<Uuid>,
    body: &Value,
) -> Result<Option<(say::Shown, String)>, String> {
    let issue = body["issue"]
        .as_str()
        .and_then(|i| Uuid::parse_str(i).ok())
        .ok_or("no issue")?;
    // Read again now: what was removed meanwhile is not announced.
    let found = st.store.get(ws, ModelKind::Issue, issue).await;
    let Some(row) = found.map_err(|_| "the database did not answer".to_string())? else {
        return Ok(None);
    };
    // An issue that moved to another team since is not that team's news any more.
    if team_id.is_none() || row.id_field("team_id") != team_id {
        return Ok(None);
    }
    let Some(issue) = shown(st, ws, &row).await else {
        return Ok(None);
    };
    let actor = match body["actor"].as_str().and_then(|a| Uuid::parse_str(a).ok()) {
        Some(a) => match model::connector_actor_name(ws, a) {
            Some(name) => Some(name.to_string()),
            None => st
                .store
                .get(ws, ModelKind::User, a)
                .await
                .ok()
                .flatten()
                .map(|u| u.str("name").to_string()),
        },
        None => None,
    };
    let lead = match (body["action"].as_str(), actor) {
        (Some("create"), Some(who)) => format!("{who} created"),
        (Some("create"), None) => "Created".to_string(),
        (_, Some(who)) => format!("{who} moved it to {}", issue.status),
        (_, None) => format!("Moved to {}", issue.status),
    };
    Ok(Some((issue, lead)))
}

fn slack_error(e: &ConnectorError) -> String {
    match e {
        ConnectorError::Revoked => "Slack refused the app's token".into(),
        ConnectorError::RateLimited(_) => "Slack asked to wait".into(),
        ConnectorError::NotFound => "Slack does not know the channel".into(),
        _ => "Slack did not take it".into(),
    }
}
