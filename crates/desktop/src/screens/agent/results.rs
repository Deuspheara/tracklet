//! What a tool answered, read for showing: which card fits it. The same reading as the web app's
//! (`apps/web/src/features/agent/results.ts`).
//!
//! Owns: `Card`, `Issue`, `Project`, `card_of`, `state_kind`.
//! Not allowed: gpui, state access.
use serde_json::Value;

/// An issue as an answer names it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Issue {
    pub identifier: String,
    pub title: String,
    pub state: Option<String>,
    /// The state's kind, where the answer says it.
    pub kind: Option<i64>,
    pub priority: Option<i64>,
    pub assignee: Option<String>,
    pub project: Option<String>,
    pub labels: Vec<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    pub status: Option<String>,
    pub done: i64,
    pub issues: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    Issues { issues: Vec<Issue>, total: i64 },
    Issue(Box<Issue>),
    Projects(Vec<Project>),
    Names(Vec<String>),
}

/// The lists that are shown as names.
const LISTS: [&str; 7] = [
    "teams",
    "labels",
    "cycles",
    "initiatives",
    "documents",
    "views",
    "dashboards",
];

fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(Into::into)
}

fn issue(v: &Value) -> Option<Issue> {
    let state = &v["state"];
    Some(Issue {
        identifier: text(&v["identifier"])?,
        title: v["title"].as_str()?.into(),
        state: text(state)
            .or_else(|| text(&state["name"]))
            .or_else(|| text(&v["status"])),
        kind: state["kind"].as_i64(),
        priority: v["priority"].as_i64(),
        assignee: text(&v["assignee"]),
        project: text(&v["project"]),
        labels: v["labels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(text)
            .collect(),
        description: text(&v["description"]),
    })
}

fn project(v: &Value) -> Option<Project> {
    Some(Project {
        name: text(&v["name"])?,
        status: text(&v["status"]),
        done: v["done"].as_i64().unwrap_or(0),
        issues: v["issues"].as_i64().unwrap_or(0),
    })
}

/// Every entry of the list `v` read by `one`; `None` unless each can be.
fn every<T>(v: &Value, one: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    v.as_array()?.iter().map(one).collect()
}

/// The kind of an issue's state: what the answer says, else what its name suggests.
pub fn state_kind(of: &Issue) -> i64 {
    if let Some(kind) = of.kind {
        return kind;
    }
    let name = of.state.as_deref().unwrap_or_default().to_lowercase();
    let has = |word| name.contains(word);
    if has("backlog") {
        0
    } else if has("progress") || has("review") {
        2
    } else if has("done") {
        3
    } else if has("cancel") || has("duplicate") {
        4
    } else {
        1
    }
}

/// The card that shows `result`, or none for what only needs saying.
pub fn card_of(result: &Value) -> Option<Card> {
    if !result.is_object() {
        return None;
    }
    if let Some(issues) = every(&result["issues"], issue) {
        let total = result["total"].as_i64().unwrap_or(issues.len() as i64);
        return Some(Card::Issues { issues, total });
    }
    let one = if result["issue"].is_null() {
        result
    } else {
        &result["issue"]
    };
    if let Some(found) = issue(one) {
        return Some(Card::Issue(Box::new(found)));
    }
    if let Some(projects) = every(&result["projects"], project) {
        return Some(Card::Projects(projects));
    }
    for key in LISTS {
        let Some(list) = result[key].as_array() else {
            continue;
        };
        let names: Vec<String> = list
            .iter()
            .filter_map(|e| {
                ["name", "title", "key"]
                    .iter()
                    .find_map(|field| text(&e[*field]))
            })
            .collect();
        return (!names.is_empty()).then_some(Card::Names(names));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_answer_gets_the_card_that_fits_it() {
        let list = card_of(&json!({"total": 9, "issues": [
            {"identifier": "ENG-1", "title": "a", "state": {"name": "Doing", "kind": 2}},
            {"identifier": "ENG-2", "title": "b", "status": "In review"},
        ]}));
        let Some(Card::Issues { issues, total }) = list else {
            panic!("a list");
        };
        assert_eq!(total, 9);
        assert_eq!(issues.iter().map(state_kind).collect::<Vec<_>>(), [2, 2]);
        assert_eq!(issues[0].state.as_deref(), Some("Doing"));
        let none = card_of(&json!({"issues": []}));
        assert_eq!(
            none,
            Some(Card::Issues {
                issues: vec![],
                total: 0
            })
        );
        let one = card_of(&json!({"issue": {"identifier": "ENG-1", "title": "a"}}));
        assert!(matches!(one, Some(Card::Issue(_))));
        let bare = card_of(&json!({"identifier": "ENG-1", "title": "a", "state": "Done"}));
        assert!(matches!(bare, Some(Card::Issue(i)) if state_kind(&i) == 3));
        let projects = card_of(&json!({"projects": [{"name": "Web", "issues": 4, "done": 1}]}));
        assert!(matches!(projects, Some(Card::Projects(p)) if p[0].issues == 4));
        assert_eq!(
            card_of(&json!({"teams": [{"key": "ENG"}, {"name": "Ops"}]})),
            Some(Card::Names(vec!["ENG".into(), "Ops".into()]))
        );
        assert_eq!(card_of(&json!({"labels": []})), None);
        assert_eq!(card_of(&json!({"ok": true})), None);
        assert_eq!(card_of(&json!("done")), None);
    }
}
