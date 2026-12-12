//! What each of Slack's requests does, once `verified` (ADR 0032, sections 2 to 4): events
//! (`url_verification`, `link_shared`, `app_uninstalled`, `tokens_revoked`), `/tracklet`, the
//! message shortcut and the new issue form. Everything a person asks is done as their linked
//! Tracklet account, with their rights read now.
//!
//! Owns: `events`, `command`, `interaction`, `shown`.
//! Not allowed: answering Slack anything but `200` once the signature held (see `mod.rs`).
use super::say::{self, Shown};
use super::{Linked, fine, later, link, verified};
use crate::api::{self, NewIssue, View};
use crate::state::AppState;
use crate::throttle::ClientIp;
use axum::{
    Json,
    body::Body,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use connectors::slack::is_slack_id;
use model::ModelKind;
use serde_json::{Value, json};
use std::sync::Arc;
use sync_server::{AuthCtx, Scopes, Store};
use uuid::Uuid;

/// Most links previewed in one message.
const MAX_PREVIEWS: usize = 5;
/// Most teams offered in the form.
const MAX_TEAMS: usize = 100;
/// The form's and the shortcut's names, as the manifest registers them.
pub const NEW_ISSUE_VIEW: &str = "tracklet_new_issue";
pub const FROM_MESSAGE: &str = "tracklet_issue_from_message";

fn ctx(ws: Uuid, account: Uuid) -> AuthCtx {
    AuthCtx {
        user_id: account,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    }
}

fn app_ok(st: &AppState, v: &Value) -> bool {
    let app = st
        .integrations
        .slack
        .as_ref()
        .map(|s| s.settings().app_id.as_str());
    v["api_app_id"].as_str().is_some() && v["api_app_id"].as_str() == app
}

/// An answer only the person sees.
fn private(text: &str) -> Response {
    Json(json!({ "response_type": "ephemeral", "text": say::escape(text) })).into_response()
}

/// An issue as Slack shows it, read from the store.
pub(crate) async fn shown(st: &AppState, ws: Uuid, issue: &model::Row) -> Option<Shown> {
    let team = st
        .store
        .get(ws, ModelKind::Team, issue.id_field("team_id")?)
        .await
        .ok()??;
    let state = match issue.id_field("state_id") {
        Some(s) => st.store.get(ws, ModelKind::WorkflowState, s).await.ok()?,
        None => None,
    };
    let assignee = match issue.id_field("assignee_id") {
        Some(u) => st.store.get(ws, ModelKind::User, u).await.ok()?,
        None => None,
    };
    let identifier = format!("{}-{}", team.str("key"), issue.int("number"));
    let url = super::page(st, ws, &format!("issue/{identifier}")).await;
    Some(Shown {
        title: issue.str("title").to_string(),
        status: state.map_or("No status".into(), |s| s.str("name").to_string()),
        assignee: assignee.map(|u| u.str("name").to_string()),
        identifier,
        url,
    })
}

// ---- Events ----

pub(super) async fn events(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (slack, bytes) = match verified(&st, &address, &headers, body, false).await {
        Ok(v) => v,
        Err(refused) => return refused,
    };
    let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
        return (axum::http::StatusCode::BAD_REQUEST, "not JSON").into_response();
    };
    match v["type"].as_str() {
        Some("url_verification") => {
            let challenge = v["challenge"].as_str().unwrap_or_default();
            return Json(json!({ "challenge": say::clip(challenge, 200) })).into_response();
        }
        Some("event_callback") => {}
        _ => return fine(),
    }
    if !app_ok(&st, &v) {
        return fine();
    }
    // Slack retries an event with a new signature: its id is taken once.
    let id = v["event_id"].as_str().unwrap_or_default();
    if id.is_empty() || !super::first_time(&st, &format!("event:{id}")).await {
        return fine();
    }
    let team = v["team_id"].as_str().unwrap_or_default();
    happened(&st, slack, team, &v["event"]).await;
    fine()
}

/// Why the event ends the connection, when it does.
fn ends_connection(event: &Value) -> Option<&'static str> {
    match event["type"].as_str() {
        Some("app_uninstalled") => Some("the app was uninstalled from Slack: connect again"),
        Some("tokens_revoked")
            if event["tokens"]["bot"]
                .as_array()
                .is_some_and(|b| !b.is_empty()) =>
        {
            Some("Slack revoked the app's token: connect again")
        }
        _ => None,
    }
}

/// What one event of Slack workspace `team` does.
async fn happened(st: &AppState, slack: Arc<connectors::slack::Slack>, team: &str, event: &Value) {
    // An uninstall is never dropped, by a limit or for want of room: it is done now.
    if let Some(why) = ends_connection(event) {
        if let Some(linked) = super::connection_unlimited(st, team).await
            && let Err(e) = crate::integrations::release(st, linked.id, why).await
        {
            tracing::warn!(connection = %linked.id, error = %e, "a Slack uninstall was not applied");
        }
        return;
    }
    let Some(linked) = super::connection(st, team).await else {
        return;
    };
    match event["type"].as_str() {
        // The composer's previews would show a link before the person chose to post it.
        Some("link_shared") if event["source"].as_str() != Some("composer") => {
            let (st, event) = (st.clone(), event.clone());
            later(async move { preview(&st, &slack, &linked, &event).await });
        }
        _ => {}
    }
}

/// Previews of the Tracklet issues a linked person posted, in a public channel no other
/// organisation shares.
async fn preview(st: &AppState, slack: &connectors::slack::Slack, linked: &Linked, e: &Value) {
    let (Some(user), Some(channel), Some(ts)) = (
        e["user"].as_str(),
        e["channel"].as_str(),
        e["message_ts"].as_str(),
    ) else {
        return;
    };
    let Some(account) = link::person(st, linked, user).await else {
        return;
    };
    let c = linked.reference();
    if !matches!(slack.open_channel(&c, channel).await, Ok(true)) {
        return;
    }
    let slug: Option<String> =
        sqlx::query_scalar("SELECT slug FROM workspaces_index WHERE workspace_id = $1")
            .bind(linked.ws)
            .fetch_optional(&st.pg)
            .await
            .ok()
            .flatten();
    let Some(slug) = slug else { return };
    let Ok(v) = api::view(st, &ctx(linked.ws, account)).await else {
        return;
    };
    let mut unfurls = serde_json::Map::new();
    for l in e["links"]
        .as_array()
        .into_iter()
        .flatten()
        .take(MAX_PREVIEWS)
    {
        let Some(url) = l["url"].as_str() else {
            continue;
        };
        let Some((at, identifier)) = say::issue_address(&st.cfg.public_url, url) else {
            continue;
        };
        if !at.eq_ignore_ascii_case(&slug) {
            continue;
        }
        let Some(row) = api::resolve_issue(&v, &identifier) else {
            continue;
        };
        if let Some(issue) = shown(st, linked.ws, &row).await {
            unfurls.insert(
                url.to_string(),
                json!({ "blocks": say::issue_blocks(&issue, None) }),
            );
        }
    }
    if unfurls.is_empty() {
        return;
    }
    if let Err(e) = slack.unfurl(&c, channel, ts, Value::Object(unfurls)).await {
        tracing::warn!(connection = %linked.id, error = %e, "a Slack preview was not shown");
    }
}

// ---- /tracklet ----

/// The fields of a form, each once: a repeated one is refused.
fn form(bytes: &[u8]) -> Option<std::collections::BTreeMap<String, String>> {
    let mut out = std::collections::BTreeMap::new();
    for (k, v) in url::form_urlencoded::parse(bytes) {
        if out.insert(k.into_owned(), v.into_owned()).is_some() {
            return None;
        }
    }
    Some(out)
}

const HELP: &str = "/tracklet ENG-12: see an issue\n/tracklet new [title]: create an issue\n\
                    /tracklet link: link your Slack account to Tracklet\n\
                    Or use \"Create a Tracklet issue\" from a message's menu.";

/// The fields of `/tracklet`, by name.
type Fields = std::collections::BTreeMap<String, String>;

fn get<'a>(f: &'a Fields, k: &str) -> &'a str {
    f.get(k).map(String::as_str).unwrap_or_default()
}

pub(super) async fn command(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (slack, bytes) = match verified(&st, &address, &headers, body, true).await {
        Ok(v) => v,
        Err(refused) => return refused,
    };
    let Some(f) = form(&bytes) else {
        return (axum::http::StatusCode::BAD_REQUEST, "a field is repeated").into_response();
    };
    if get(&f, "api_app_id") != slack.settings().app_id {
        return fine();
    }
    // A person of another organisation in a shared channel is no one here.
    if f.contains_key("user_team") && get(&f, "user_team") != get(&f, "team_id") {
        return private("Tracklet answers only people of the Slack workspace it is connected to.");
    }
    let Some(linked) = super::connection(&st, get(&f, "team_id")).await else {
        return private("This Slack workspace is not connected to Tracklet.");
    };
    asked(&st, &slack, &linked, &f).await
}

/// What the person typed after `/tracklet`, answered as their linked account.
async fn asked(
    st: &AppState,
    slack: &connectors::slack::Slack,
    linked: &Linked,
    f: &Fields,
) -> Response {
    let settings = super::page(st, linked.ws, "settings/notifications").await;
    let text = get(f, "text").trim();
    let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    match word.to_ascii_lowercase().as_str() {
        "" | "help" => return private(HELP),
        "link" => return private(&format!("Link your Slack account here: {settings}")),
        _ => {}
    }
    let Some(account) = link::person(st, linked, get(f, "user_id")).await else {
        return private(&format!(
            "Link your Slack account to Tracklet first: {settings}"
        ));
    };
    let Ok(v) = api::view(st, &ctx(linked.ws, account)).await else {
        return private("Tracklet could not be read: try again.");
    };
    if word.eq_ignore_ascii_case("new") {
        return open_form(slack, linked, &v, get(f, "trigger_id"), rest.trim()).await;
    }
    look_up(st, linked, &v, word).await
}

/// `/tracklet new`: the form, titled with what followed.
async fn open_form(
    slack: &connectors::slack::Slack,
    linked: &Linked,
    v: &View,
    trigger: &str,
    title: &str,
) -> Response {
    let meta = json!({}).to_string();
    let view = new_issue_view(v, title, "", &meta);
    match slack.open_view(&linked.reference(), trigger, view).await {
        Ok(()) => fine(),
        Err(e) => {
            tracing::warn!(connection = %linked.id, error = %e, "the Slack form did not open");
            private("The form could not be opened: try again.")
        }
    }
}

/// `/tracklet ENG-12`: not found and not visible answer the same.
async fn look_up(st: &AppState, linked: &Linked, v: &View, word: &str) -> Response {
    match api::resolve_issue(v, &word.to_ascii_uppercase()) {
        Some(row) => match shown(st, linked.ws, &row).await {
            Some(issue) => Json(json!({
                "response_type": "ephemeral",
                "text": say::escape(&format!("{} {}", issue.identifier, say::clip(&issue.title, 200))),
                "blocks": say::issue_blocks(&issue, None),
            }))
            .into_response(),
            None => private("No such issue."),
        },
        None => private(&format!("No such issue. {HELP}")),
    }
}

/// The new issue form: the teams the person is in, a title and a description. `meta` comes back
/// with the submission (the message it came from).
fn new_issue_view(v: &View, title: &str, description: &str, meta: &str) -> Value {
    let mut teams: Vec<(&str, &str)> = v
        .of(ModelKind::Team)
        .map(|t| (t.str("key"), t.str("name")))
        .collect();
    teams.sort_by_key(|t| t.1.to_lowercase());
    let options: Vec<Value> = teams
        .iter()
        .take(MAX_TEAMS)
        .map(|(key, name)| json!({ "text": say::plain(&say::clip(name, 70)), "value": key }))
        .collect();
    let mut team = json!({
        "type": "input", "block_id": "team", "label": say::plain("Team"),
        "element": { "type": "static_select", "action_id": "team", "options": options },
    });
    if let Some(first) = options.first() {
        team["element"]["initial_option"] = first.clone();
    }
    let mut title_input = json!({
        "type": "plain_text_input", "action_id": "title", "max_length": 250,
    });
    if !title.is_empty() {
        title_input["initial_value"] = json!(say::clip(title, 250));
    }
    let mut description_input = json!({
        "type": "plain_text_input", "action_id": "description", "multiline": true,
        "max_length": 3000,
    });
    if !description.is_empty() {
        description_input["initial_value"] = json!(say::clip(description, 3000));
    }
    json!({
        "type": "modal",
        "callback_id": NEW_ISSUE_VIEW,
        "title": say::plain("New Tracklet issue"),
        "submit": say::plain("Create"),
        "close": say::plain("Cancel"),
        "private_metadata": meta,
        "blocks": [
            team,
            { "type": "input", "block_id": "title", "label": say::plain("Title"), "element": title_input },
            { "type": "input", "block_id": "description", "optional": true,
              "label": say::plain("Description"), "element": description_input },
        ],
    })
}

// ---- Interactions ----

pub(super) async fn interaction(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (slack, bytes) = match verified(&st, &address, &headers, body, true).await {
        Ok(v) => v,
        Err(refused) => return refused,
    };
    let Some(p) = payload(&bytes) else {
        return (axum::http::StatusCode::BAD_REQUEST, "no payload").into_response();
    };
    if !app_ok(&st, &p) {
        return fine();
    }
    let team = p["team"]["id"].as_str().unwrap_or_default();
    let user = p["user"]["id"].as_str().unwrap_or_default();
    // Someone of another organisation in a shared channel is no one here.
    if p["user"]["team_id"].as_str().is_some_and(|t| t != team) || !is_slack_id(user) {
        return fine();
    }
    let Some(linked) = super::connection(&st, team).await else {
        return fine();
    };
    acted(&st, slack, linked, user, &p).await
}

/// The `payload` field of an interaction.
fn payload(bytes: &[u8]) -> Option<Value> {
    let field = form(bytes).and_then(|f| f.get("payload").cloned())?;
    serde_json::from_str(&field).ok()
}

async fn acted(
    st: &AppState,
    slack: Arc<connectors::slack::Slack>,
    linked: Linked,
    user: &str,
    p: &Value,
) -> Response {
    match (p["type"].as_str(), p["callback_id"].as_str()) {
        (Some("message_action"), Some(FROM_MESSAGE)) => {
            from_message(st, &slack, &linked, user, p).await
        }
        (Some("view_submission"), _)
            if p["view"]["callback_id"].as_str() == Some(NEW_ISSUE_VIEW) =>
        {
            submit(st, slack, linked, user, p).await
        }
        _ => fine(),
    }
}

/// The message shortcut: the form, filled from the message.
async fn from_message(
    st: &AppState,
    slack: &Arc<connectors::slack::Slack>,
    linked: &Linked,
    user: &str,
    p: &Value,
) -> Response {
    let c = linked.reference();
    let channel = p["channel"]["id"].as_str().unwrap_or_default();
    let Some(account) = link::person(st, linked, user).await else {
        let settings = super::page(st, linked.ws, "settings/notifications").await;
        let body = json!({
            "channel": channel,
            "user": user,
            "text": format!("Link your Slack account to Tracklet first: {settings}"),
        });
        let (slack, c) = (slack.clone(), c.clone());
        later(async move {
            let _ = slack.call(&c, "chat.postEphemeral", body).await;
        });
        return fine();
    };
    let message = &p["message"];
    let text = say::from_slack(message["text"].as_str().unwrap_or_default(), 4000);
    let ts = message["ts"].as_str().unwrap_or_default();
    let title = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let permalink = if is_slack_id(channel) && !ts.is_empty() {
        slack.permalink(&c, channel, ts).await.ok()
    } else {
        None
    };
    let quoted: String = text.lines().map(|l| format!("> {l}\n")).collect();
    let description = match &permalink {
        Some(link) => format!("{quoted}\nFrom Slack: {link}"),
        None => quoted,
    };
    let Ok(v) = api::view(st, &ctx(linked.ws, account)).await else {
        return fine();
    };
    let meta = json!({ "channel": channel, "ts": ts }).to_string();
    let view = new_issue_view(&v, &say::clip(title, 200), &description, &meta);
    if let Err(e) = slack
        .open_view(&c, p["trigger_id"].as_str().unwrap_or_default(), view)
        .await
    {
        tracing::warn!(connection = %linked.id, error = %e, "the Slack form did not open");
    }
    fine()
}

fn form_error(block: &str, text: &str) -> Response {
    Json(json!({ "response_action": "errors", "errors": { block: text } })).into_response()
}

/// The form sent: the issue created as the person, with their rights now.
async fn submit(
    st: &AppState,
    slack: Arc<connectors::slack::Slack>,
    linked: Linked,
    user: &str,
    p: &Value,
) -> Response {
    let Some(account) = link::person(st, &linked, user).await else {
        return form_error(
            "title",
            "Link your Slack account to Tracklet first (Settings, Notifications).",
        );
    };
    let values = &p["view"]["state"]["values"];
    let team = values["team"]["team"]["selected_option"]["value"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let title = say::clip(
        values["title"]["title"]["value"]
            .as_str()
            .unwrap_or_default()
            .trim(),
        250,
    );
    let description = values["description"]["description"]["value"]
        .as_str()
        .map(|d| say::clip(d, 4000));
    if title.is_empty() {
        return form_error("title", "A title is needed.");
    }
    let ctx = ctx(linked.ws, account);
    let Ok(v) = api::view(st, &ctx).await else {
        return form_error("title", "Tracklet could not be read: try again.");
    };
    // The team is checked again: it must be one the person reads now.
    if api::resolve_team(&v, &team).is_none() {
        return form_error("team", "Choose one of your teams.");
    }
    let new: NewIssue = match serde_json::from_value(json!({
        "team": team, "title": title, "description": description,
    })) {
        Ok(n) => n,
        Err(_) => return form_error("title", "That issue could not be read."),
    };
    let id = match api::create_in(st, &ctx, &v, new, account).await {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(connection = %linked.id, error = %e.1, "an issue from Slack was refused");
            return form_error("title", "Tracklet refused this issue.");
        }
    };
    let meta: Value = serde_json::from_str(p["view"]["private_metadata"].as_str().unwrap_or("{}"))
        .unwrap_or_default();
    let (st, user) = (st.clone(), user.to_string());
    later(async move {
        let Ok(Some(row)) = st.store.get(linked.ws, ModelKind::Issue, id).await else {
            return;
        };
        let Some(issue) = shown(&st, linked.ws, &row).await else {
            return;
        };
        let c = linked.reference();
        let message = say::issue_message(&issue, Some("You created"));
        if let Err(e) = slack.post(&c, &user, message).await {
            tracing::warn!(connection = %linked.id, error = %e, "Slack was not told of an issue");
        }
        // A reply in the message's thread: identifier and link only, in an open channel.
        let (Some(channel), Some(ts)) = (meta["channel"].as_str(), meta["ts"].as_str()) else {
            return;
        };
        if ts.is_empty() || !matches!(slack.open_channel(&c, channel).await, Ok(true)) {
            return;
        }
        let reply = json!({
            "thread_ts": ts,
            "text": say::escape(&format!("{} was created in Tracklet", issue.identifier)),
            "blocks": [{
                "type": "section",
                "text": say::plain(&format!("{} was created in Tracklet", issue.identifier)),
                "accessory": {
                    "type": "button", "text": say::plain("Open"), "url": issue.url,
                    "action_id": "open",
                },
            }],
        });
        if let Err(e) = slack.post(&c, channel, reply).await {
            tracing::warn!(connection = %linked.id, error = %e, "no reply in the Slack thread");
        }
    });
    Json(json!({ "response_action": "clear" })).into_response()
}
