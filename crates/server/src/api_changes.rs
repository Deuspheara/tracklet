//! What changed in a project over a while (TRK-210): `GET /api/v1/projects/{id}/changes`, so
//! that people and agents catch up without opening every issue.
//!
//! Owns: `routes`, `changes`. Entry point: `routes` (merged by `lib.rs`).
//! Read from the caller's own view: a guest sees their teams' issues only, a private team the
//! caller is not in is absent from the changes and from the counts alike.
//! Not allowed: writing anything. A shared digest built from this must use what every member
//! can read (TRK-210, decision 4), not one person's view.
use crate::api::{View, identifier};
use crate::api_doc::ErrorBody;
use crate::api_planning::context;
use crate::api_projects::resolve_project;
use crate::{error::*, state::*};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::get,
};
use model::*;
use serde::Deserialize;
use serde_json::{Value as J, json};
use std::collections::{HashMap, HashSet};
use utoipa::IntoParams;
use uuid::Uuid;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// How far back a caller may look.
const LONGEST: i64 = 30 * DAY;
/// Most issues and changes answered; the oldest are left out past these.
const MAX_ISSUES: usize = 200;
const MAX_CHANGES: usize = 1_000;
/// Longest preview of a comment, in characters (as the web activity).
const PREVIEW: usize = 160;
const PRIORITIES: [&str; 5] = ["none", "urgent", "high", "medium", "low"];

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/projects/{id}/changes", get(project_changes))
}

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Window {
    pub workspace: Option<Uuid>,
    /// From when: milliseconds since 1970, `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM[:SS]Z`, or a while
    /// back such as `24h` or `7d`. The last 24 hours when left out; at most 30 days back.
    pub since: Option<String>,
    /// Until when, in the same forms; now when left out.
    pub until: Option<String>,
}

/// `text` as a time, `now` being the time "24h" counts back from.
fn moment(text: &str, now: i64) -> Option<i64> {
    let t = text.trim();
    if let Ok(ms) = t.parse::<i64>() {
        return Some(ms);
    }
    if let Some((n, unit)) = t
        .strip_suffix('h')
        .map(|n| (n, HOUR))
        .or_else(|| t.strip_suffix('d').map(|n| (n, DAY)))
        && let Ok(n) = n.parse::<i64>()
    {
        return (n >= 0).then(|| now - n * unit);
    }
    let day = recurrence::iso_day(t.get(..10)?)? * DAY;
    let rest = &t[10..];
    if rest.is_empty() {
        return Some(day);
    }
    let clock = rest.strip_prefix('T')?.strip_suffix('Z')?;
    let parts: Vec<i64> = clock
        .split(':')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (h, m, s) = match parts.as_slice() {
        [h, m] => (*h, *m, 0),
        [h, m, s] => (*h, *m, *s),
        _ => return None,
    };
    ((0..24).contains(&h) && (0..60).contains(&m) && (0..60).contains(&s))
        .then(|| day + h * HOUR + m * 60_000 + s * 1_000)
}

fn window(w: &Window, now: i64) -> ApiResult<(i64, i64)> {
    let read = |text: &Option<String>, name: &str, or: i64| match text.as_deref() {
        None => Ok(or),
        Some(t) => moment(t, now).ok_or_else(|| {
            ApiError::bad(format!(
                "{name}: give milliseconds, YYYY-MM-DD, YYYY-MM-DDTHH:MMZ, or 24h / 7d"
            ))
        }),
    };
    let until = read(&w.until, "until", now)?;
    let since = read(&w.since, "since", until - DAY)?;
    if since > until {
        return Err(ApiError::bad("since is after until"));
    }
    if now - since > LONGEST {
        return Err(ApiError::bad("since: at most 30 days back"));
    }
    Ok((since, until))
}

/// Who made a change, as readers see them.
fn by(v: &View, ws: Uuid, actor: Option<Uuid>) -> J {
    let actor = actor.unwrap_or_default();
    if let Some(name) = connector_actor_name(ws, actor) {
        return json!({ "id": actor, "name": name, "is_agent": false });
    }
    if actor == automation_actor_id(ws) {
        return json!({ "id": actor, "name": "Tracklet", "is_agent": false });
    }
    let person = v.get(ModelKind::User, actor);
    json!({
        "id": actor,
        "name": person.map(|p| p.str("name")),
        "is_agent": person.is_some_and(|p| p.int("kind") == USER_AGENT),
    })
}

/// A stored history value of `field` as people read it.
fn said(v: &View, field: &str, stored: Option<&str>) -> Option<String> {
    let stored = stored.filter(|s| !s.is_empty())?;
    let name = |kind: ModelKind, id: &str| {
        Uuid::parse_str(id)
            .ok()
            .and_then(|id| v.get(kind, id))
            .map_or_else(|| "unknown".to_string(), |r| r.str("name").to_string())
    };
    let kind = match field {
        "state_id" => ModelKind::WorkflowState,
        "assignee_id" | "delegate_agent_id" => ModelKind::User,
        "label_ids" => ModelKind::Label,
        "project_id" => ModelKind::Project,
        "cycle_id" => ModelKind::Cycle,
        "parent_id" => {
            return Some(
                Uuid::parse_str(stored)
                    .ok()
                    .and_then(|id| v.get(ModelKind::Issue, id))
                    .map_or_else(|| "an issue".into(), |r| identifier(v, r)),
            );
        }
        "priority" => {
            return Some(
                stored
                    .parse::<usize>()
                    .ok()
                    .and_then(|p| PRIORITIES.get(p))
                    .map_or_else(|| stored.to_string(), ToString::to_string),
            );
        }
        _ => return Some(stored.to_string()),
    };
    Some(
        stored
            .split(',')
            .filter(|p| !p.is_empty())
            .map(|p| name(kind, p))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The kind of the workflow state a stored history value names.
fn state_kind(v: &View, stored: Option<&str>) -> Option<i64> {
    let id = Uuid::parse_str(stored?).ok()?;
    v.get(ModelKind::WorkflowState, id).map(|s| s.int("kind"))
}

/// The plain text of a rich-text field, cut to `PREVIEW` characters.
fn preview(row: &Row, field: &str) -> String {
    let text = match row.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b),
        _ => String::new(),
    };
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > PREVIEW {
        let mut cut: String = flat.chars().take(PREVIEW).collect();
        cut.push('…');
        cut
    } else {
        flat
    }
}

/// One change, before it is grouped.
struct Change {
    issue: Uuid,
    at: i64,
    actor: Option<Uuid>,
    body: J,
}

/// The newest `max_changes` changes, grouped by issue (latest change first, at most
/// `max_issues`), each issue's changes oldest first; and whether some were left out.
fn group(
    mut found: Vec<Change>,
    max_changes: usize,
    max_issues: usize,
) -> (Vec<(Uuid, Vec<Change>)>, bool) {
    found.sort_by_key(|c| std::cmp::Reverse(c.at));
    let mut truncated = found.len() > max_changes;
    found.truncate(max_changes);
    let mut by_issue: HashMap<Uuid, Vec<Change>> = HashMap::new();
    let mut order: Vec<Uuid> = vec![];
    for c in found {
        if !by_issue.contains_key(&c.issue) {
            order.push(c.issue);
        }
        by_issue.entry(c.issue).or_default().push(c);
    }
    if order.len() > max_issues {
        truncated = true;
        order.truncate(max_issues);
    }
    let grouped = order
        .into_iter()
        .map(|id| {
            let mut list = by_issue.remove(&id).unwrap_or_default();
            list.reverse();
            (id, list)
        })
        .collect();
    (grouped, truncated)
}

/// What changed in project `project` between `since` and `until`, as `v` (one reader's view)
/// shows it.
pub(crate) fn changes(v: &View, ws: Uuid, project: &Row, since: i64, until: i64) -> J {
    let within = |at: i64| at >= since && at <= until;
    let live = |r: &Row| v.get(ModelKind::IssueTrash, issue_trash_id(r.id)).is_none();
    // The project's issues now, and those that left it in the window.
    let left: HashSet<Uuid> = v
        .of(ModelKind::IssueHistory)
        .filter(|h| h.str("field") == "project_id" && within(h.int("created_at")))
        .filter(|h| h.get("from_value").and_then(Value::as_str) == Some(&project.id.to_string()))
        .filter_map(|h| h.id_field("issue_id"))
        .collect();
    let issues: HashMap<Uuid, &Row> = v
        .of(ModelKind::Issue)
        .filter(|r| r.id_field("project_id") == Some(project.id) || left.contains(&r.id))
        .filter(|r| live(r))
        .map(|r| (r.id, r))
        .collect();
    let of = |r: &Row| r.id_field("issue_id").filter(|i| issues.contains_key(i));
    let mut found: Vec<Change> = vec![];
    let mut count: HashMap<&str, usize> = HashMap::new();
    let mut tally = |key: &'static str| *count.entry(key).or_default() += 1;

    for issue in issues.values() {
        if within(issue.int("created_at")) {
            tally("created");
            found.push(Change {
                issue: issue.id,
                at: issue.int("created_at"),
                actor: issue.id_field("creator_id"),
                body: json!({ "kind": "created" }),
            });
        }
    }
    for h in v.of(ModelKind::IssueHistory) {
        let (Some(issue), at) = (of(h), h.int("created_at")) else {
            continue;
        };
        let field = h.str("field");
        // What the forges did is told by their links, below.
        if !within(at) || field == GIT_HISTORY_FIELD || field == EXTERNAL_HISTORY_FIELD {
            continue;
        }
        let from = h.get("from_value").and_then(Value::as_str);
        let to = h.get("to_value").and_then(Value::as_str);
        let actor = h.id_field("actor_id");
        let kind = match field {
            "state_id" => {
                let (was, now) = (state_kind(v, from), state_kind(v, to));
                let done = |k: Option<i64>| k.is_some_and(|k| k >= STATE_DONE);
                if done(now) && !done(was) {
                    tally("closed");
                    "closed"
                } else if done(was) && !done(now) {
                    tally("reopened");
                    "reopened"
                } else {
                    "state"
                }
            }
            "project_id" if to == Some(&project.id.to_string()) => "added_to_project",
            "project_id" if from == Some(&project.id.to_string()) => "left_project",
            "assignee_id" => "assigned",
            "delegate_agent_id" => "delegated",
            "label_ids" => "labels",
            "parent_id" => "parent",
            "cycle_id" => "cycle",
            other => other,
        };
        let mut body = json!({ "kind": kind, "field": field });
        if let Some(from) = said(v, field, from) {
            body["from"] = json!(from);
        }
        if let Some(to) = said(v, field, to) {
            body["to"] = json!(to);
        }
        if let Some(provider) = actor.and_then(|a| connector_actor_name(ws, a)) {
            body["via"] = json!(provider.to_lowercase());
        }
        found.push(Change {
            issue,
            at,
            actor,
            body,
        });
    }
    for c in v.of(ModelKind::Comment) {
        if let Some(issue) = of(c)
            && within(c.int("created_at"))
        {
            tally("comments");
            found.push(Change {
                issue,
                at: c.int("created_at"),
                actor: c.id_field("author_id"),
                body: json!({ "kind": "comment", "text": preview(c, "body") }),
            });
        }
    }
    // Description edits (TRK-209): numbered as `get_description_history` numbers them.
    let mut versions: HashMap<Uuid, Vec<&Row>> = HashMap::new();
    for d in v.of(ModelKind::IssueDescriptionVersion) {
        if let Some(issue) = of(d) {
            versions.entry(issue).or_default().push(d);
        }
    }
    for (issue, mut rows) in versions {
        rows.sort_by_key(|r| (r.int("created_at"), r.id));
        for at in 0..rows.len() {
            let row = rows[at];
            if !within(row.int("updated_at")) {
                continue;
            }
            // The version kept from before the first edit is no edit of the window.
            if at == 0 && rows.len() > 1 && !within(row.int("created_at")) {
                continue;
            }
            let (added, removed) = crate::api_description::counts_of(&rows, at);
            tally("description_edits");
            found.push(Change {
                issue,
                at: row.int("updated_at"),
                actor: row.id_field("author_id"),
                body: json!({
                    "kind": "description",
                    "version": at + 1,
                    "added": added,
                    "removed": removed,
                }),
            });
        }
    }
    // Branches people and agents work on (TRK-208).
    for b in v.of(ModelKind::IssueWorkspace) {
        if let Some(issue) = of(b)
            && within(b.int("updated_at"))
        {
            let status = match b.int("status") {
                WORKSPACE_COMMITTED => "committed",
                WORKSPACE_PUSHED => "pushed",
                _ => "uncommitted",
            };
            found.push(Change {
                issue,
                at: b.int("updated_at"),
                actor: b.id_field("user_id"),
                body: json!({ "kind": "branch", "branch": b.str("branch"), "status": status }),
            });
        }
    }
    // Pull and merge requests opened, merged or closed.
    for l in v
        .of(ModelKind::GitLink)
        .chain(v.of(ModelKind::ExternalLink))
    {
        let at = l.int("source_updated_at").max(l.int("created_at"));
        if l.int("kind") != GIT_PULL_REQUEST || !within(at) {
            continue;
        }
        let Some(issue) = of(l) else { continue };
        let provider = match l.model {
            ModelKind::GitLink => "github",
            _ => l.str("provider"),
        };
        let state = match l.int("state") {
            GIT_DRAFT => "draft",
            GIT_MERGED => "merged",
            GIT_CLOSED => "closed",
            _ => "open",
        };
        if state == "merged" {
            tally("pull_requests_merged");
        }
        found.push(Change {
            issue,
            at,
            actor: Some(connector_actor_id(ws, provider)),
            body: json!({
                "kind": "pull_request",
                "repository": l.str("repo"),
                "number": l.int("number"),
                "title": l.str("title"),
                "state": state,
                "url": l.str("url"),
                "via": provider,
            }),
        });
    }

    let (grouped, truncated) = group(found, MAX_CHANGES, MAX_ISSUES);
    let mut people: HashMap<Uuid, usize> = HashMap::new();
    let listed: Vec<J> = grouped
        .into_iter()
        .map(|(id, list)| {
            let issue = issues[&id];
            let state = issue
                .id_field("state_id")
                .and_then(|s| v.get(ModelKind::WorkflowState, s))
                .map(|s| s.str("name").to_string());
            let changes: Vec<J> = list
                .into_iter()
                .map(|c| {
                    *people.entry(c.actor.unwrap_or_default()).or_default() += 1;
                    let mut body = c.body;
                    body["at"] = json!(c.at);
                    body["by"] = by(v, ws, c.actor);
                    body
                })
                .collect();
            json!({
                "identifier": identifier(v, issue),
                "title": issue.str("title"),
                "state": state,
                "in_project": issue.id_field("project_id") == Some(project.id),
                "changes": changes,
            })
        })
        .collect();
    let mut people: Vec<(Uuid, usize)> = people.into_iter().collect();
    people.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let people: Vec<J> = people
        .into_iter()
        .map(|(actor, n)| {
            let mut who = by(v, ws, Some(actor));
            who["changes"] = json!(n);
            who
        })
        .collect();
    let n = |key: &str| count.get(key).copied().unwrap_or(0);
    json!({
        "project": { "id": project.id, "name": project.str("name") },
        "since": since,
        "until": until,
        "summary": {
            "issues": listed.len(),
            "created": n("created"),
            "closed": n("closed"),
            "reopened": n("reopened"),
            "comments": n("comments"),
            "description_edits": n("description_edits"),
            "pull_requests_merged": n("pull_requests_merged"),
        },
        "people": people,
        "issues": listed,
        "truncated": truncated,
    })
}

#[utoipa::path(
    get, path = "/api/v1/projects/{id}/changes", operation_id = "projectChanges", tag = "projects",
    params(("id" = String, Path, description = "Project name or id."), Window),
    responses((status = 200, description = "What changed in the project's issues between `since` and `until`, as the caller may read it: `summary` (counts of issues changed, `created`, `closed`, `reopened`, `comments`, `description_edits`, `pull_requests_merged`), `people` (who made how many changes), and `issues`, latest change first, each `{identifier, title, state, in_project, changes}` with its changes oldest first: `{at, by: {id, name, is_agent}, kind}` where kind is `created`, `state`, `closed`, `reopened`, `assigned`, `delegated`, `priority`, `labels`, `added_to_project`, `left_project`, … (with `from` and `to`), `comment` (`text`, at most 160 characters), `description` (`version`, `added`, `removed` lines: see `getDescriptionVersion`), `branch` or `pull_request` (`state`, `url`). At most 200 issues and 1,000 changes, the newest; `truncated` says when some were left out.", body = Object),
        (status = 400, description = "A missing workspace, an unknown project, or a time not understood or more than 30 days back.", body = ErrorBody))
)]
pub(crate) async fn project_changes(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<String>,
    Query(q): Query<Window>,
) -> ApiResult<Json<J>> {
    let (ctx, v) = context(&st, &a, q.workspace).await?;
    let now = st.engine.clock.now_ms();
    let (since, until) = window(&q, now)?;
    let project = resolve_project(&v, &id)?;
    let project = v
        .get(ModelKind::Project, project)
        .ok_or_else(|| ApiError::not_found("project not found"))?;
    Ok(Json(changes(&v, ctx.workspace_id, project, since, until)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_in_every_form() {
        let now = 30 * DAY + 5 * HOUR;
        assert_eq!(moment("1700000000000", now), Some(1_700_000_000_000));
        assert_eq!(moment("24h", now), Some(now - DAY));
        assert_eq!(moment("7d", now), Some(now - 7 * DAY));
        assert_eq!(moment("1970-01-02", now), Some(DAY));
        assert_eq!(
            moment("1970-01-02T03:04Z", now),
            Some(DAY + 3 * HOUR + 4 * 60_000)
        );
        assert_eq!(
            moment("1970-01-02T03:04:05Z", now),
            Some(DAY + 3 * HOUR + 4 * 60_000 + 5_000)
        );
        for bad in [
            "yesterday",
            "-2h",
            "1970-01-02T25:00Z",
            "1970-01-02T03:04",
            "1970-13-01",
        ] {
            assert_eq!(moment(bad, now), None, "{bad}");
        }
    }

    #[test]
    fn a_window_is_at_most_thirty_days_back() {
        let now = 100 * DAY;
        let w = |since: &str| Window {
            since: Some(since.into()),
            ..Default::default()
        };
        assert_eq!(window(&Window::default(), now).unwrap(), (now - DAY, now));
        assert!(window(&w("30d"), now).is_ok());
        assert!(window(&w("31d"), now).is_err());
        let backwards = Window {
            since: Some("1h".into()),
            until: Some("2h".into()),
            ..Default::default()
        };
        assert!(window(&backwards, now).is_err());
    }

    #[test]
    fn the_newest_are_kept_and_the_cut_is_told() {
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let change = |issue, at| Change {
            issue,
            at,
            actor: None,
            body: json!({}),
        };
        let found = || {
            vec![
                change(a, 1),
                change(b, 2),
                change(a, 3),
                change(c, 4),
                change(a, 5),
            ]
        };
        let times = |g: &[(Uuid, Vec<Change>)]| -> Vec<(Uuid, Vec<i64>)> {
            g.iter()
                .map(|(id, l)| (*id, l.iter().map(|c| c.at).collect()))
                .collect()
        };
        let (all, cut) = group(found(), 10, 10);
        assert!(!cut);
        assert_eq!(
            times(&all),
            [(a, vec![1, 3, 5]), (c, vec![4]), (b, vec![2])]
        );
        let (few, cut) = group(found(), 3, 10);
        assert!(cut, "changes capped");
        assert_eq!(times(&few), [(a, vec![3, 5]), (c, vec![4])]);
        let (two, cut) = group(found(), 10, 2);
        assert!(cut, "issues capped");
        assert_eq!(times(&two), [(a, vec![1, 3, 5]), (c, vec![4])]);
    }
}
