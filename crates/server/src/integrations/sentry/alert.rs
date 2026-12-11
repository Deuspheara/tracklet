//! Sentry's alert-rule action "Create a Tracklet issue": its settings, and the alert that fires.
//!
//! Owns: `alert_settings`, `action_of`, `alert`, `Skipped`.
//! Must not: take a status, a host or an address from a body.
use super::issue_link::{Shown, write_link};
use super::request::*;
use super::*;

/// The alert action's settings, as Sentry sends them: a list of `{name, value}` (or an object).
pub(super) fn settings_of(v: &Value) -> std::collections::BTreeMap<String, String> {
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let mut found = std::collections::BTreeMap::new();
    match v {
        Value::Array(items) => {
            for item in items {
                if let (Some(name), Some(value)) = (item["name"].as_str(), text(&item["value"])) {
                    found.insert(name.to_string(), value);
                }
            }
        }
        Value::Object(map) => {
            for (name, value) in map {
                if let Some(value) = text(value) {
                    found.insert(name.clone(), value);
                }
            }
        }
        _ => {}
    }
    found
}

/// Text from Sentry, shown in Tracklet: no control characters but line breaks, at most `max`.
pub(super) fn clean(v: &str, max: usize) -> String {
    v.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// What the alert action asks for, read against Tracklet.
pub(super) struct Action {
    pub(super) team: Uuid,
    pub(super) team_key: String,
    pub(super) labels: Vec<Uuid>,
    /// Label names Tracklet does not know in that team.
    pub(super) unknown: Vec<String>,
    pub(super) priority: i64,
}

/// At most this many labels from one action.
pub(super) const MAX_ALERT_LABELS: usize = 10;

/// The action's settings, read: `None` when the team is not found (said as for Create).
pub(super) fn action_of(
    view: &api::View,
    settings: &std::collections::BTreeMap<String, String>,
) -> Result<Option<Action>, String> {
    let team_key = clean(settings.get("team").map_or("", String::as_str), 20);
    let Some(team) = api::resolve_team(view, &team_key).filter(|_| !team_key.is_empty()) else {
        return Ok(None);
    };
    let priority = match settings.get("priority").map(|p| p.trim()) {
        None | Some("") => 0,
        Some(p) => match p.parse::<i64>() {
            Ok(n) if (0..=4).contains(&n) => n,
            _ => return Err(format!("\"{}\" is not a Tracklet priority.", clean(p, 20))),
        },
    };
    let (mut labels, mut unknown) = (vec![], vec![]);
    let wanted = settings.get("labels").map_or("", String::as_str);
    for name in wanted
        .split(',')
        .map(|l| clean(l, 64))
        .filter(|l| !l.is_empty())
    {
        if labels.len() + unknown.len() >= MAX_ALERT_LABELS {
            return Err(format!("At most {MAX_ALERT_LABELS} labels."));
        }
        match crate::api_projects::resolve_labels(view, team, std::slice::from_ref(&name)) {
            Ok(found) => labels.extend(found),
            Err(_) => unknown.push(name),
        }
    }
    labels.dedup();
    Ok(Some(Action {
        team,
        team_key: view
            .get(ModelKind::Team, team)
            .map_or(team_key, |t| t.str("key").to_string()),
        labels,
        unknown,
        priority,
    }))
}

/// A rule with the action "Create a Tracklet issue" is being saved: its settings are checked now,
/// so that a mistake shows in Sentry rather than when the alert fires. Nothing is kept: Sentry
/// sends the settings again with each alert, and they are checked again then.
pub(super) async fn alert_settings(
    State(st): State<AppState>,
    ClientIp(address): ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let (_, v) = match verified(&st, &address, &headers, body).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let installation = v["installationId"].as_str().unwrap_or_default();
    let Some(at) = installed(&st, installation).await else {
        return say(
            StatusCode::NOT_FOUND,
            "This Sentry organization is not connected to Tracklet.",
        );
    };
    if !st.webhooks.allow_hook(at.id.as_bytes()) {
        return say(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many requests: try again.",
        );
    }
    let ctx = system_ctx(at.ws, connector_actor_id(at.ws, NAME));
    let Ok(view) = api::view_as(&st, &ctx).await else {
        return say(
            StatusCode::SERVICE_UNAVAILABLE,
            "Tracklet could not be read: try again.",
        );
    };
    match action_of(&view, &settings_of(&v["fields"])) {
        Err(message) => say(StatusCode::BAD_REQUEST, &message),
        Ok(None) => not_reachable(),
        Ok(Some(a)) if !a.unknown.is_empty() => say(
            StatusCode::BAD_REQUEST,
            &format!(
                "Not a label of team {}: {}.",
                a.team_key,
                a.unknown.join(", ")
            ),
        ),
        Ok(Some(_)) => Json(json!({})).into_response(),
    }
}

/// An alert that went nowhere, as admins read it: `what` names the rule and the Sentry project
/// (`alert "Worker panics" on project api`), `problem` says why. Kept as a dead letter of the
/// connection, shown as it is.
#[derive(Debug)]
pub struct Skipped {
    pub what: String,
    pub problem: String,
}

impl std::fmt::Display for Skipped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.what, self.problem)
    }
}

impl std::error::Error for Skipped {}

/// Worth another try: Tracklet or Sentry did not answer.
pub(super) fn again(why: String) -> anyhow::Error {
    ConnectorError::Unavailable(why).into()
}

/// An issue alert fired (`event_alert`, delivery of connection `connection`), from a rule with the
/// action "Create a Tracklet issue": one Tracklet issue per Sentry issue, in the team the action
/// names when that team took the issue's project, made as Create makes it; then Sentry is told.
/// An alert for a Sentry issue already linked changes nothing. Answers whether anything was
/// written; an alert that cannot go anywhere is a [`Skipped`] error, kept as a dead letter.
pub async fn alert(st: &AppState, connection: Uuid, body: &[u8]) -> anyhow::Result<bool> {
    let Some(sentry) = st.integrations.sentry.clone() else {
        anyhow::bail!("this server has no Sentry integration");
    };
    let v: Value = serde_json::from_slice(body)?;
    let event = &v["data"]["event"];
    let issue = match &event["issue_id"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let rule = clean(
        v["data"]["triggered_rule"].as_str().unwrap_or_default(),
        120,
    );
    let rule = if rule.is_empty() {
        "an alert".to_string()
    } else {
        rule
    };
    // Where the alert came from, once known: the Sentry project, else the Sentry issue.
    let skip = |place: &str, problem: String| -> anyhow::Error {
        Skipped {
            what: format!("alert \"{rule}\" on {place}"),
            problem,
        }
        .into()
    };
    let unplaced = format!("Sentry issue {}", clean(&issue, 30));
    if !is_issue_id(&issue) {
        return Err(skip("Sentry", "the alert names no Sentry issue".into()));
    }
    let settings = settings_of(&v["data"]["issue_alert"]["settings"]);
    if !settings.contains_key("team") {
        let why = "the alert's action names no Tracklet team".into();
        return Err(skip(&unplaced, why));
    }
    let row: Option<(Uuid, String, String, Uuid)> = sqlx::query_as(
        "SELECT workspace_id, account, external_id, created_by FROM connections
         WHERE id = $1 AND provider = 'sentry' AND revoked_at IS NULL",
    )
    .bind(connection)
    .fetch_optional(&st.pg)
    .await?;
    let Some((ws, org, external, by)) = row else {
        return Ok(false);
    };
    let at = Installed {
        id: connection,
        ws,
        org,
        external,
        by,
    };
    // The project and the title as Sentry says them now, not as the delivery does.
    let seen = match sentry.issue(&at.reference(), &issue).await {
        Ok(seen) => seen,
        Err(e @ (ConnectorError::Unavailable(_) | ConnectorError::RateLimited(_))) => {
            return Err(e.into());
        }
        Err(e) => {
            return Err(skip(
                &unplaced,
                format!("Sentry did not show the issue: {e}"),
            ));
        }
    };
    let place = format!("project {}", seen.project);
    let ctx = system_ctx(ws, connector_actor_id(ws, NAME));
    let view = api::view_as(st, &ctx)
        .await
        .map_err(|e| again(format!("Tracklet could not be read: {}", e.1)))?;
    let a = match action_of(&view, &settings) {
        Ok(Some(a)) => a,
        Ok(None) => {
            let key = clean(settings.get("team").map_or("", String::as_str), 20);
            return Err(skip(&place, format!("no team {key} in Tracklet")));
        }
        Err(why) => {
            let why = format!("the alert's action is not understood: {why}");
            return Err(skip(&place, why));
        }
    };
    if !takes(st, ws, a.team, &seen.project).await {
        let why = format!(
            "team {} does not take Sentry project {}",
            a.team_key, seen.project
        );
        return Err(skip(&place, why));
    }
    if !a.unknown.is_empty() {
        tracing::warn!(%ws, labels = ?a.unknown, "labels of a Sentry alert are not known: left out");
    }
    // One issue per Sentry issue, under the same lock as Create, however often it fires.
    let mut lock = st.pg.begin().await?;
    let key = format!("sentry-create:{connection}:{issue}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&key)
        .execute(&mut *lock)
        .await?;
    let linked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sentry_issue_links
                        WHERE connection_id = $1 AND sentry_issue = $2)",
    )
    .bind(connection)
    .bind(&issue)
    .fetch_one(&mut *lock)
    .await?;
    if linked {
        lock.commit().await?;
        return Ok(false);
    }
    let link = sentry.issue_url(&at.org, &issue).unwrap_or_default();
    let title = match clean(event["title"].as_str().unwrap_or_default(), 250) {
        t if t.is_empty() && seen.title.is_empty() => "Sentry issue".to_string(),
        t if t.is_empty() => clean(&seen.title, 250),
        t => t,
    };
    let mut description = format!("Sentry alert **{rule}** fired for this issue.\n");
    for (name, value) in [("Level", "level"), ("Where", "culprit")] {
        let value = clean(event[value].as_str().unwrap_or_default(), 300);
        if !value.is_empty() {
            description.push_str(&format!("\n- {name}: {value}"));
        }
    }
    description.push_str(&format!("\n\nFrom Sentry: {link}"));
    let new: NewIssue = serde_json::from_value(json!({
        "team": a.team.to_string(), "title": title, "description": description,
        "priority": a.priority, "label_ids": a.labels,
    }))?;
    let id = match api::create_in(st, &ctx, &view, new, at.by).await {
        Ok(id) => id,
        Err(e) if e.0.is_server_error() => return Err(again(e.1)),
        Err(e) => return Err(skip(&place, format!("Tracklet refused the issue: {}", e.1))),
    };
    sqlx::query(
        "INSERT INTO sentry_issue_links
             (connection_id, sentry_issue, issue_id, workspace_id, project, created)
         VALUES ($1, $2, $3, $4, $5, true) ON CONFLICT DO NOTHING",
    )
    .bind(connection)
    .bind(&issue)
    .bind(id)
    .bind(ws)
    .bind(&seen.project)
    .execute(&mut *lock)
    .await?;
    lock.commit().await?;
    let shown = Shown {
        short_id: seen.short_id.clone(),
        title: seen.title.clone(),
        resolved: seen.status == "resolved",
    };
    if let Err(e) = write_link(st, &sentry, &at, &issue, &seen.project, a.team, id, &shown).await {
        tracing::warn!(%ws, error = %e, "the Sentry link was not written");
    }
    // Sentry did not ask for this issue, so it is told, to show it with the Sentry issue. Not
    // tried again: the Tracklet issue and its link stay, and the reason is kept.
    let number = st
        .store
        .get(ws, ModelKind::Issue, id)
        .await?
        .map_or(0, |i| i.int("number"));
    let url =
        crate::integrations::slack::page(st, ws, &format!("issue/{}-{number}", a.team_key)).await;
    let told = sentry
        .link_external(
            &at.reference(),
            &issue,
            &url,
            &a.team_key,
            &number.to_string(),
        )
        .await;
    if let Err(e) = told {
        let why = format!(
            "{}-{number} was made from the alert, but Sentry was not told of it: {e}",
            a.team_key
        );
        return Err(skip(&place, why));
    }
    Ok(true)
}
