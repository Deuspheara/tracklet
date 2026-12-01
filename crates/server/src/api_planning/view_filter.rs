//! The conditions of a saved view: said with names and words here, stored in the clause form the
//! desktop and the browser app read (`{"f": field, "o": operator, "v": values}`).
//!
//! Owns: `Condition`, `Show`, `clause`, `shown`, `display_json`, `display_shown`. Pure: names
//! are looked up in the `View` it is given.
use super::{cycle_id, find, live, person, word};
use crate::api::{View, resolve_team};
use crate::error::*;
use model::*;
use serde::Deserialize;
use serde_json::{Map, Value as J, json};
use utoipa::ToSchema;
use uuid::Uuid;

const STATUSES: [&str; 5] = ["backlog", "todo", "started", "done", "canceled"];
const PRIORITIES: [&str; 5] = ["none", "urgent", "high", "medium", "low"];
/// API operator and its stored form.
const OPERATORS: [&str; 5] = ["is", "is_not", "any", "all", "none"];
/// Fields whose values are fixed words, stored as text.
const WORDS: [(&str, &[&str]); 3] = [
    ("due", &["overdue", "today", "week", "none"]),
    (
        "relation",
        &[
            "blocked",
            "blocking",
            "related",
            "duplicate",
            "parent",
            "sub",
            "none",
        ],
    ),
    ("links", &["pull_request", "file", "none"]),
];
/// Display options by API word and stored name.
const GROUPINGS: [(&str, &str); 10] = [
    ("status", "Status"),
    ("assignee", "Assignee"),
    ("project", "Project"),
    ("priority", "Priority"),
    ("cycle", "Cycle"),
    ("label", "Label"),
    ("parent", "Parent"),
    ("team", "Team"),
    ("milestone", "Milestone"),
    ("none", "None"),
];
const ORDERINGS: [(&str, &str); 7] = [
    ("priority", "Priority"),
    ("updated", "Updated"),
    ("time_in_status", "TimeInStatus"),
    ("created", "Created"),
    ("due", "Due"),
    ("title", "Title"),
    ("manual", "Manual"),
];
const COMPLETED: [(&str, &str); 4] = [
    ("all", "All"),
    ("week", "Week"),
    ("month", "Month"),
    ("none", "None"),
];

/// One condition as asked for.
#[derive(Deserialize, ToSchema)]
pub(super) struct Condition {
    field: String,
    /// "is" when omitted.
    op: Option<String>,
    values: Vec<String>,
}

/// How a view lays its issues out, as asked for.
#[derive(Deserialize, Default, ToSchema)]
pub(super) struct Show {
    pub group_by: Option<String>,
    pub order_by: Option<String>,
    pub completed: Option<String>,
    /// "list" or "board".
    pub layout: Option<String>,
}

/// The stored clause of `c`. `team` is the view's, which "current" and cycle numbers need.
pub(super) fn clause(
    v: &View,
    me: Uuid,
    team: Option<Uuid>,
    now_ms: i64,
    c: &Condition,
) -> ApiResult<J> {
    let field = c.field.as_str();
    let op = c.op.as_deref().unwrap_or("is");
    word(&OPERATORS, op, "op")?;
    if c.values.is_empty() {
        return Err(ApiError::bad(format!("{field}: give at least one value")));
    }
    let values = c
        .values
        .iter()
        .map(|w| value(v, me, team, now_ms, field, w))
        .collect::<ApiResult<Vec<J>>>()?;
    Ok(json!({ "f": field, "o": op.to_ascii_lowercase(), "v": values }))
}

fn value(
    v: &View,
    me: Uuid,
    team: Option<Uuid>,
    now_ms: i64,
    field: &str,
    wanted: &str,
) -> ApiResult<J> {
    let lower = wanted.to_ascii_lowercase();
    // "none" asks for issues without one.
    let unset = lower == "none";
    let id_of = |kind, wanted: &str| find(v, kind, "name", wanted, live).map(|r| json!(r.id));
    if let Some((_, words)) = WORDS.iter().find(|w| w.0 == field) {
        word(words, wanted, field)?;
        return Ok(json!({ "t": lower }));
    }
    let number = || {
        wanted
            .parse::<i64>()
            .map_err(|_| ApiError::bad(format!("{field}: not a whole number: {wanted}")))
    };
    Ok(match field {
        "status" => json!(word(&STATUSES, wanted, "status")?),
        "priority" => match wanted.parse::<i64>() {
            Ok(n @ 0..=4) => json!(n),
            _ => json!(word(&PRIORITIES, wanted, "priority")?),
        },
        "estimate" if unset => json!("none"),
        "estimate" | "time_in_status" => json!(number()?),
        "assignee" | "creator" | "delegate" | "subscriber" => match lower.as_str() {
            "me" | "none" => json!(lower),
            _ => json!(person(v, me, wanted)?),
        },
        "label" | "project" | "milestone" | "cycle" | "team" if unset => json!("none"),
        "label" => id_of(ModelKind::Label, wanted)?,
        "project" => id_of(ModelKind::Project, wanted)?,
        "milestone" => id_of(ModelKind::Milestone, wanted)?,
        "team" => json!(
            resolve_team(v, wanted)
                .ok_or_else(|| ApiError::not_found(format!("unknown team: {wanted}")))?
        ),
        "cycle" => match team {
            Some(team) => json!(cycle_id(v, team, wanted, now_ms)?),
            None => id_of(ModelKind::Cycle, wanted)?,
        },
        "title" => json!({ "t": wanted }),
        "created" | "completed" => {
            if !["1d", "1w", "1m", "3m", "1y"].contains(&lower.as_str())
                && iso_day(wanted).is_none()
            {
                return Err(ApiError::bad(format!(
                    "{field}: use 1d, 1w, 1m, 3m, 1y or YYYY-MM-DD"
                )));
            }
            json!({ "t": lower })
        }
        _ => {
            return Err(ApiError::bad(format!(
                "unknown field: {field} (status, priority, assignee, creator, delegate, \
                 subscriber, label, project, milestone, cycle, team, estimate, time_in_status, \
                 due, relation, links, created, completed, title)"
            )));
        }
    })
}

/// A stored clause with ids and numbers said as names and words again.
pub(super) fn shown(v: &View, clause: &J) -> J {
    let field = clause["f"].as_str().unwrap_or("");
    let said = |value: &J| -> String {
        if let Some(t) = value["t"].as_str() {
            return t.to_string();
        }
        if let Some(n) = value.as_i64() {
            let words: &[&str] = match field {
                "status" => &STATUSES,
                "priority" => &PRIORITIES,
                _ => &[],
            };
            return usize::try_from(n)
                .ok()
                .and_then(|n| words.get(n))
                .map_or_else(|| n.to_string(), |w| w.to_string());
        }
        let text = value.as_str().unwrap_or("");
        let Ok(id) = Uuid::parse_str(text) else {
            return text.to_string();
        };
        [
            ModelKind::User,
            ModelKind::Label,
            ModelKind::Project,
            ModelKind::Milestone,
            ModelKind::Cycle,
            ModelKind::Team,
        ]
        .iter()
        .find_map(|k| v.get(*k, id))
        .map_or_else(|| text.to_string(), |r| r.str("name").to_string())
    };
    let values: Vec<String> = clause["v"]
        .as_array()
        .into_iter()
        .flatten()
        .map(said)
        .collect();
    json!({ "field": field, "op": clause["o"], "values": values })
}

/// `display` (the stored options, or nothing yet) with what `show` asks for.
pub(super) fn display_json(display: &J, show: &Show) -> ApiResult<J> {
    let mut out = display.as_object().cloned().unwrap_or_else(Map::new);
    let mut put = |key: &str, asked: &Option<String>, names: &[(&str, &str)]| -> ApiResult<()> {
        if let Some(asked) = asked {
            let words: Vec<&str> = names.iter().map(|n| n.0).collect();
            let at = word(&words, asked, key)? as usize;
            out.insert(key.into(), json!(names[at].1));
        }
        Ok(())
    };
    put("grouping", &show.group_by, &GROUPINGS)?;
    put("ordering", &show.order_by, &ORDERINGS)?;
    put("completed", &show.completed, &COMPLETED)?;
    if let Some(layout) = &show.layout {
        let board = word(&["list", "board"], layout, "layout")? == 1;
        out.insert("board".into(), json!(board));
    }
    Ok(J::Object(out))
}

/// The stored display options in the API's words.
pub(super) fn display_shown(display: &J) -> J {
    let said = |key: &str, names: &[(&'static str, &str)], or: &'static str| {
        names
            .iter()
            .find(|n| display[key].as_str() == Some(n.1))
            .map_or(or, |n| n.0)
    };
    json!({
        "group_by": said("grouping", &GROUPINGS, "status"),
        "order_by": said("ordering", &ORDERINGS, "priority"),
        "completed": said("completed", &COMPLETED, "all"),
        "layout": if display["board"] == json!(true) { "board" } else { "list" },
    })
}
