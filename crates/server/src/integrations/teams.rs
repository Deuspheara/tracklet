//! Microsoft Teams on the server (ADR 0035): the bot's messaging address, the channels it learns
//! from Teams' requests, and each team's news posted to the channels it chose.
//!
//! Every request is checked before anything in it is used: content type and size, then the Bot
//! Connector's token (signature, issuer, audience, time), then that the activity is Teams' and
//! from the address the token names, then its organisation (a live connection's tenant), then
//! recorded so that it is taken once. Once the token holds, Teams is answered `200` whatever
//! happens next; slower work (listing a team's channels) is done after the answer.
//!
//! The bot learns a team's channels when it is added to the team (the Bot Connector lists them)
//! and when one is made, renamed or deleted; it forgets them when it is removed. Private and
//! shared channels are never taken. A channel learnt is a `connection_streams` row a team may
//! choose (as Slack's), and its choice a `chat` webhook row (`slack::notify::routes_changed`).
//!
//! Owns: `routes`, `deliver`, `card`. Tables: `teams_channels`, `connection_streams` (Teams'
//! rows), `slack_requests` (Teams' requests taken, under `teams:` keys).
//! Not allowed: acting for a Teams user (people are not linked yet), posting a description or a
//! comment, sending the bot's token anywhere but a checked `serviceUrl`.
use super::slack::{self, fine, later, say::Shown};
use crate::clock::now_secs;
use crate::state::AppState;
use crate::throttle::ClientIp;
use axum::{
    Router,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use connectors::ConnectorError;
use connectors::teams::{
    Channel, Teams, is_conversation_id, is_tenant_id, jwt::Refusal, jwt::Verified,
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

/// Largest request taken (Teams' activities are small).
const MAX_BODY: usize = 256 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest title shown in a card.
const MAX_TITLE: usize = 200;

pub fn routes() -> Router<AppState> {
    Router::new().route("/webhooks/teams/messages", post(messages))
}

/// A Microsoft organisation connected to a Tracklet workspace.
#[derive(Clone, Copy, Debug)]
struct Linked {
    id: Uuid,
}

/// A refusal before the token held: the only errors Teams is ever answered.
fn refuse(status: StatusCode, why: &str) -> Response {
    (status, why.to_string()).into_response()
}

async fn messages(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let Some(teams) = st.integrations.teams.clone() else {
        return refuse(StatusCode::NOT_FOUND, "Teams is not set up here");
    };
    if let Some(refusal) = unfit(&headers) {
        return refusal;
    }
    let Some(mut slot) = st.webhooks.slot(Some(&address)) else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "busy");
    };
    // The token first: nothing the body says is used before it holds.
    let verified = match check_token(&st, &teams, &headers).await {
        Ok(v) => v,
        Err(refusal) => return refusal,
    };
    slot.proven();
    let activity = match read(body).await {
        Ok(activity) => activity,
        Err(refusal) => return refusal,
    };
    if let Err(e) = verified.fits(&activity) {
        return refused(&st, e).await;
    }
    // From here on Teams hears `200`: it retries what fails, and a refusal tells it nothing.
    let Some(service_url) = teams.service_url(&verified.service_url) else {
        tracing::warn!("a Teams request named a service address that is not Microsoft's");
        return fine();
    };
    accept(&st, &teams, &service_url, &activity).await;
    fine()
}

fn text(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// The refusal for a content type or a declared size that is not a Teams activity's.
fn unfit(headers: &HeaderMap) -> Option<Response> {
    let kind = text(headers, header::CONTENT_TYPE)
        .and_then(|t| t.split(';').next())
        .map(str::trim);
    if kind != Some("application/json") {
        return Some(refuse(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unexpected content type",
        ));
    }
    let declared = text(headers, header::CONTENT_LENGTH).and_then(|l| l.parse::<usize>().ok());
    declared
        .is_some_and(|l| l > MAX_BODY)
        .then(|| refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large"))
}

/// The Bot Connector's token, checked.
#[allow(clippy::result_large_err)]
async fn check_token(
    st: &AppState,
    teams: &Teams,
    headers: &HeaderMap,
) -> Result<Verified, Response> {
    let token = text(headers, header::AUTHORIZATION);
    match teams.verify(token, now_secs()).await {
        Ok(v) => Ok(v),
        Err(Refusal::Unavailable) => Err(refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "cannot check tokens now",
        )),
        Err(e) => Err(refused(st, e).await),
    }
}

/// The activity, read within its size and time.
#[allow(clippy::result_large_err)]
async fn read(body: Body) -> Result<Value, Response> {
    let bytes = match tokio::time::timeout(READ_TIMEOUT, axum::body::to_bytes(body, MAX_BODY)).await
    {
        Ok(Ok(b)) => b,
        Ok(Err(_)) => return Err(refuse(StatusCode::PAYLOAD_TOO_LARGE, "too large")),
        Err(_) => return Err(refuse(StatusCode::REQUEST_TIMEOUT, "too slow")),
    };
    serde_json::from_slice(&bytes).map_err(|_| refuse(StatusCode::BAD_REQUEST, "not JSON"))
}

/// Take a checked activity for its organisation's connection, once.
async fn accept(st: &AppState, teams: &Arc<Teams>, service_url: &str, activity: &Value) {
    let tenant = activity["channelData"]["tenant"]["id"]
        .as_str()
        .or(activity["conversation"]["tenantId"].as_str())
        .map(str::to_ascii_lowercase)
        .filter(|t| is_tenant_id(t));
    let Some(tenant) = tenant else {
        return;
    };
    let (id, conversation) = (
        activity["id"].as_str().unwrap_or_default(),
        activity["conversation"]["id"].as_str().unwrap_or_default(),
    );
    if id.is_empty() || id.len() > 200 || conversation.len() > 300 {
        return;
    }
    // The bot's removal is never dropped by a limit: it is what stops posts.
    let removal = activity["type"].as_str() == Some("installationUpdate")
        || activity["channelData"]["eventType"]
            .as_str()
            .is_some_and(|e| e.ends_with("Removed") || e.ends_with("Deleted"));
    let Some(linked) = connection(st, &tenant, !removal).await else {
        return;
    };
    // A token holds for an hour: the same activity is taken once.
    if !slack::first_time(st, &format!("teams:{conversation}:{id}")).await {
        return;
    }
    if let Err(e) = take(st, teams, linked, service_url, activity).await {
        tracing::warn!(connection = %linked.id, error = %e, "a Teams request was not applied");
    }
}

/// A request whose token or activity did not hold: the operator hears of it.
async fn refused(st: &AppState, e: Refusal) -> Response {
    let _ = super::alerts::note(&st.pg, super::alerts::BAD_SIGNATURE).await;
    let status = if e == Refusal::Endorsement {
        StatusCode::FORBIDDEN
    } else {
        StatusCode::UNAUTHORIZED
    };
    refuse(status, &e.to_string())
}

/// The live connection of tenant `tenant`; within its allowance of requests when `limited`.
async fn connection(st: &AppState, tenant: &str, limited: bool) -> Option<Linked> {
    let id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM connections
         WHERE provider = 'teams' AND external_id = $1 AND revoked_at IS NULL",
    )
    .bind(tenant)
    .fetch_optional(&st.pg)
    .await
    .ok()
    .flatten();
    let id = id?;
    // Teams' senders are many customers': each connection has its own allowance.
    if limited && !st.webhooks.allow_hook(id.as_bytes()) {
        tracing::warn!(connection = %id, "too many Teams requests: dropped");
        return None;
    }
    Some(Linked { id })
}

/// Whether `members` (an activity's `membersAdded` or `membersRemoved`) names the bot itself.
fn names_bot(members: &Value, bot: Option<&str>) -> bool {
    let Some(bot) = bot.filter(|b| !b.is_empty()) else {
        return false;
    };
    members
        .as_array()
        .is_some_and(|m| m.iter().any(|x| x["id"].as_str() == Some(bot)))
}

/// What one verified activity does: only what the bot's own team membership and the channels
/// of its teams change.
async fn take(
    st: &AppState,
    teams: &Arc<Teams>,
    linked: Linked,
    service_url: &str,
    activity: &Value,
) -> sqlx::Result<()> {
    let data = &activity["channelData"];
    let Some(team) = data["team"]["id"]
        .as_str()
        .filter(|t| is_conversation_id(t))
    else {
        return Ok(());
    };
    let team_name = data["team"]["name"].as_str().map(clean);
    let bot = activity["recipient"]["id"].as_str();
    let added = |st: &AppState| {
        let (st, teams) = (st.clone(), teams.clone());
        let (team, service_url) = (team.to_string(), service_url.to_string());
        later(async move { list(&st, &teams, linked, &team, &service_url).await });
    };
    match (activity["type"].as_str(), data["eventType"].as_str()) {
        (Some("conversationUpdate"), Some("teamMemberAdded"))
            if names_bot(&activity["membersAdded"], bot) =>
        {
            // Its General channel has the team's id, and no name.
            let general = Channel {
                id: team.to_string(),
                name: None,
            };
            learn(
                st,
                linked,
                team,
                team_name.as_deref(),
                &general,
                service_url,
            )
            .await?;
            added(st);
        }
        (Some("installationUpdate"), _) => {
            let action = activity["action"].as_str().unwrap_or_default();
            if action.starts_with("remove") {
                forget_team(st, linked, team).await?;
            } else if action.starts_with("add") {
                added(st);
            }
        }
        (Some("conversationUpdate"), Some("teamMemberRemoved"))
            if names_bot(&activity["membersRemoved"], bot) =>
        {
            forget_team(st, linked, team).await?;
        }
        (Some("conversationUpdate"), Some("teamDeleted" | "teamHardDeleted" | "teamArchived")) => {
            forget_team(st, linked, team).await?
        }
        (
            Some("conversationUpdate"),
            Some("channelCreated" | "channelRenamed" | "channelRestored"),
        ) => match connectors::teams::channel_of(&data["channel"]) {
            Some(ch) => learn(st, linked, team, team_name.as_deref(), &ch, service_url).await?,
            // A private or shared channel: never one to post a team's news in.
            None => {
                if let Some(id) = data["channel"]["id"].as_str() {
                    forget_channel(st, linked, id).await?;
                }
            }
        },
        (Some("conversationUpdate"), Some("channelDeleted")) => {
            if let Some(id) = data["channel"]["id"].as_str() {
                forget_channel(st, linked, id).await?;
            }
        }
        (Some("conversationUpdate"), Some("teamRenamed" | "teamRestored")) => {
            if let Some(name) = &team_name {
                sqlx::query(
                    "UPDATE teams_channels SET team_name = $3
                     WHERE connection_id = $1 AND team = $2",
                )
                .bind(linked.id)
                .bind(team)
                .bind(name)
                .execute(&st.pg)
                .await?;
                relabel(st, linked).await?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// A name from Teams, as shown: no control characters, bounded.
fn clean(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Keep channel `ch` of `team`, to be chosen.
async fn learn(
    st: &AppState,
    linked: Linked,
    team: &str,
    team_name: Option<&str>,
    ch: &Channel,
    service_url: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO teams_channels
             (connection_id, channel, team, team_name, channel_name, service_url)
         VALUES ($1, $2, $3,
                 -- A channel listed or made later takes the team's name already known.
                 coalesce($4, (SELECT team_name FROM teams_channels
                               WHERE connection_id = $1 AND team = $3 AND team_name IS NOT NULL
                               LIMIT 1)),
                 $5, $6)
         ON CONFLICT (connection_id, channel) DO UPDATE SET
             team = $3,
             team_name = coalesce($4, teams_channels.team_name),
             channel_name = coalesce($5, teams_channels.channel_name),
             service_url = $6,
             seen_at = now()",
    )
    .bind(linked.id)
    .bind(&ch.id)
    .bind(team)
    .bind(team_name)
    .bind(ch.name.as_deref())
    .bind(service_url)
    .execute(&st.pg)
    .await?;
    sqlx::query(
        "INSERT INTO connection_streams (connection_id, stream, label)
         SELECT connection_id, channel,
                coalesce(team_name, 'Team') || ' › '
                || coalesce(channel_name,
                            CASE WHEN channel = team THEN 'General' ELSE 'Channel' END)
         FROM teams_channels WHERE connection_id = $1 AND channel = $2
         ON CONFLICT DO NOTHING",
    )
    .bind(linked.id)
    .bind(&ch.id)
    .execute(&st.pg)
    .await?;
    relabel(st, linked).await
}

/// The names the connection screen shows: "Team › channel".
async fn relabel(st: &AppState, linked: Linked) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE connection_streams s
         SET label = coalesce(t.team_name, 'Team') || ' › '
                     || coalesce(t.channel_name,
                                 CASE WHEN t.channel = t.team THEN 'General' ELSE 'Channel' END)
         FROM teams_channels t
         WHERE s.connection_id = $1 AND t.connection_id = $1 AND s.stream = t.channel",
    )
    .bind(linked.id)
    .execute(&st.pg)
    .await?;
    Ok(())
}

/// The bot left `team` (or it is gone): its channels are no longer listed. A team's choice of
/// them stays, and posts there fail until the bot is back.
async fn forget_team(st: &AppState, linked: Linked, team: &str) -> sqlx::Result<()> {
    let gone: Vec<String> = sqlx::query_scalar(
        "DELETE FROM teams_channels WHERE connection_id = $1 AND team = $2 RETURNING channel",
    )
    .bind(linked.id)
    .bind(team)
    .fetch_all(&st.pg)
    .await?;
    forget_streams(st, linked, &gone).await
}

async fn forget_channel(st: &AppState, linked: Linked, channel: &str) -> sqlx::Result<()> {
    let gone: Vec<String> = sqlx::query_scalar(
        "DELETE FROM teams_channels WHERE connection_id = $1 AND channel = $2 RETURNING channel",
    )
    .bind(linked.id)
    .bind(channel)
    .fetch_all(&st.pg)
    .await?;
    forget_streams(st, linked, &gone).await
}

async fn forget_streams(st: &AppState, linked: Linked, channels: &[String]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM connection_streams WHERE connection_id = $1 AND stream = ANY($2)")
        .bind(linked.id)
        .bind(channels)
        .execute(&st.pg)
        .await?;
    Ok(())
}

/// After the answer: the team's channels, as the Bot Connector lists them to the bot.
async fn list(st: &AppState, teams: &Teams, linked: Linked, team: &str, service_url: &str) {
    let channels = match teams.channels(service_url, team).await {
        Ok(c) => c,
        Err(e) => {
            let id = linked.id;
            tracing::warn!(connection = %id, error = %e, "a team's Teams channels were not listed");
            return;
        }
    };
    for ch in &channels {
        if let Err(e) = learn(st, linked, team, None, ch, service_url).await {
            tracing::warn!(connection = %linked.id, error = %e, "a Teams channel was not kept");
            return;
        }
    }
}

/// An issue's news as an Adaptive Card. Tracklet's text goes in `TextRun`s, which Teams shows as
/// written (no Markdown, no mentions); the only link is the issue's own, from `PUBLIC_URL`.
pub fn card(issue: &Shown, lead: &str) -> Value {
    let mut facts = vec![issue.status.clone()];
    if let Some(a) = &issue.assignee {
        facts.push(a.clone());
    }
    let run = |text: &str, extra: Value| {
        let mut r = json!({ "type": "TextRun", "text": slack::say::clip(text, 1_000) });
        for (k, v) in extra.as_object().into_iter().flatten() {
            r[k] = v.clone();
        }
        json!({ "type": "RichTextBlock", "inlines": [r] })
    };
    let title = format!(
        "{} {}",
        issue.identifier,
        slack::say::clip(&issue.title, MAX_TITLE)
    );
    json!({
        "type": "message",
        "attachments": [{
            "contentType": "application/vnd.microsoft.card.adaptive",
            "content": {
                "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
                "type": "AdaptiveCard",
                "version": "1.4",
                "body": [
                    run(lead, json!({ "isSubtle": true })),
                    run(&title, json!({ "weight": "bolder" })),
                    run(&facts.join(" · "), json!({ "isSubtle": true })),
                ],
                "actions": [{
                    "type": "Action.OpenUrl",
                    "title": "Open in Tracklet",
                    "url": issue.url,
                }],
            },
        }],
    })
}

/// Post one queued delivery of a Teams `chat` row to its channel: `Ok(status)` like an address's
/// answer (2xx taken), `Err` why not.
pub(crate) async fn deliver(
    st: &AppState,
    ws: Uuid,
    connection: Uuid,
    team_id: Option<Uuid>,
    channel: &str,
    body: &Value,
) -> Result<u16, String> {
    let teams = st
        .integrations
        .teams
        .clone()
        .ok_or("this server has no Teams bot")?;
    let live: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM connections
         WHERE id = $1 AND workspace_id = $2 AND provider = 'teams' AND revoked_at IS NULL",
    )
    .bind(connection)
    .bind(ws)
    .fetch_optional(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    live.ok_or("Teams is no longer connected")?;
    let Some((issue, lead)) = slack::notify::news(st, ws, team_id, body).await? else {
        return Ok(204);
    };
    // Where the bot still is: a channel deleted, made private, or left is not posted to.
    let service_url: Option<String> = sqlx::query_scalar(
        "SELECT service_url FROM teams_channels WHERE connection_id = $1 AND channel = $2",
    )
    .bind(connection)
    .bind(channel)
    .fetch_optional(&st.pg)
    .await
    .map_err(|_| "the database did not answer".to_string())?;
    let service_url = service_url.ok_or("the Tracklet app is no longer in this channel")?;
    match teams
        .post(&service_url, channel, &card(&issue, &lead))
        .await
    {
        Ok(()) => Ok(200),
        Err(e) => Err(teams_error(&e)),
    }
}

fn teams_error(e: &ConnectorError) -> String {
    match e {
        ConnectorError::Revoked | ConnectorError::Refused(_) => {
            "Microsoft refused the bot's credentials".into()
        }
        ConnectorError::RateLimited(_) => "Teams asked to wait".into(),
        ConnectorError::NotFound => "the Tracklet app is no longer in this channel".into(),
        _ => "Teams did not take it".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_says_tracklets_text_as_written() {
        let issue = Shown {
            identifier: "ENG-1".into(),
            title: "**bold** [x](https://evil.example) <at>General</at>".into(),
            status: "Todo".into(),
            assignee: Some("Ada".into()),
            url: "https://tracklet.test/app/acme/issue/ENG-1".into(),
        };
        let c = card(&issue, "Ada created");
        let content = &c["attachments"][0]["content"];
        // Only text runs, which Teams does not read as Markdown; one link, the issue's.
        for block in content["body"].as_array().unwrap() {
            assert_eq!(block["type"], "RichTextBlock");
            assert_eq!(block["inlines"][0]["type"], "TextRun");
        }
        assert_eq!(
            content["body"][1]["inlines"][0]["text"],
            format!("ENG-1 {}", issue.title)
        );
        assert_eq!(content["actions"][0]["url"], issue.url);
        assert!(c.get("text").is_none() && c.get("entities").is_none());
    }
}
