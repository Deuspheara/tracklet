//! A stretch of the change log as webhook events: one per issue, comment or project that
//! changed, however many writes it took, with the row as it is now.
//!
//! Owns: `Event`, `events`.
//! Not allowed: IO.
use crate::api::{View, identifier, issue_json};
use crate::api_projects::project_json;
use crate::change_origins::Origin;
use model::*;
use protocol::{Action, SyncAction};
use serde_json::{Value as J, json};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// One thing that happened.
pub struct Event {
    /// The last change it covers.
    pub sync_id: i64,
    /// "issue", "comment" or "project".
    pub kind: &'static str,
    /// "create", "update" or "remove".
    pub action: &'static str,
    pub actor: Uuid,
    pub at: i64,
    /// Fields an update changed.
    pub changed: Vec<String>,
    pub data: J,
    /// Where each change it covers came from (`None`: a person, not a key or app).
    pub origins: Vec<Option<Origin>>,
    /// The team of the issue it is about (a comment's issue's), to filter by.
    pub team: Option<Uuid>,
}

impl Event {
    /// Whether every change it covers came from `origin`: nothing its own app needs to hear.
    pub fn only_from(&self, origin: Origin) -> bool {
        !self.origins.is_empty() && self.origins.iter().all(|o| *o == Some(origin))
    }

    /// What made its last change, without naming it: `grant`, `key` or `person`.
    pub fn origin_kind(&self) -> &'static str {
        match self.origins.last() {
            Some(Some(Origin::Grant(_))) => "grant",
            Some(Some(Origin::Key(_))) => "key",
            _ => "person",
        }
    }
}

#[derive(Default)]
struct Change {
    sync_id: i64,
    actor: Uuid,
    at: i64,
    created: bool,
    removed: bool,
    changed: BTreeSet<String>,
    origins: Vec<Option<Origin>>,
}

fn kind_of(model: ModelKind) -> Option<&'static str> {
    match model {
        ModelKind::Issue => Some("issue"),
        ModelKind::Comment => Some("comment"),
        ModelKind::Project => Some("project"),
        _ => None,
    }
}

/// What the action is about. Moving an issue to the trash, or back, changes the issue.
fn subject(view: &View, a: &SyncAction) -> Option<(ModelKind, Uuid, bool)> {
    if a.model != ModelKind::IssueTrash {
        return kind_of(a.model).map(|_| (a.model, a.model_id, false));
    }
    let named = a.data.get("issue_id").and_then(Value::as_id);
    let issue = named.or_else(|| {
        view.of(ModelKind::Issue)
            .map(|i| i.id)
            .find(|i| issue_trash_id(*i) == a.model_id)
    })?;
    Some((ModelKind::Issue, issue, true))
}

fn comment_json(view: &View, c: &Row) -> J {
    let author = c.id_field("author_id");
    let issue = c
        .id_field("issue_id")
        .and_then(|i| view.get(ModelKind::Issue, i));
    json!({
        "id": c.id,
        "issue_id": c.id_field("issue_id"),
        "issue": issue.map(|i| identifier(view, i)),
        "parent_id": c.id_field("parent_id"),
        "author_id": author,
        "author": author.and_then(|u| view.get(ModelKind::User, u)).map(|u| u.str("name")),
        "body": match c.get("body") {
            Some(Value::Bytes(b)) => markdown::markdown_of(b),
            _ => String::new(),
        },
        "created_at": c.int("created_at"),
    })
}

/// The team an event about `model` `id` belongs to.
fn team_of(view: &View, model: ModelKind, id: Uuid) -> Option<Uuid> {
    let row = view.get(model, id)?;
    match model {
        ModelKind::Issue => row.id_field("team_id"),
        ModelKind::Comment => {
            let issue = view.get(ModelKind::Issue, row.id_field("issue_id")?)?;
            issue.id_field("team_id")
        }
        _ => None,
    }
}

/// The item as an event carries it.
pub fn data(view: &View, model: ModelKind, id: Uuid) -> Option<J> {
    let row = view.get(model, id)?;
    Some(match model {
        ModelKind::Issue => {
            let mut j = issue_json(view, row);
            let trashed = view.get(ModelKind::IssueTrash, issue_trash_id(id));
            j["deleted"] = json!(trashed.is_some());
            j
        }
        ModelKind::Comment => comment_json(view, row),
        _ => project_json(view, row),
    })
}

/// The events of `actions` that someone reading `groups` may be told about, of the `wanted`
/// kinds, in the order they last changed. `view` is what that reader sees now; `origins` says
/// which transactions a key or app sent.
pub fn events(
    view: &View,
    actions: &[SyncAction],
    groups: &[Uuid],
    wanted: &[String],
    origins: &HashMap<Uuid, Origin>,
) -> Vec<Event> {
    let mut changes: HashMap<(ModelKind, Uuid), Change> = HashMap::new();
    for a in actions {
        if !a.groups.iter().any(|g| groups.contains(g)) {
            continue;
        }
        let Some((model, id, trash)) = subject(view, a) else {
            continue;
        };
        let c = changes.entry((model, id)).or_default();
        (c.sync_id, c.actor, c.at) = (a.sync_id, a.actor_id, a.ts);
        c.origins.push(origins.get(&a.tx_id).copied());
        match a.action {
            _ if trash => _ = c.changed.insert("deleted".into()),
            Action::Insert => (c.created, c.removed) = (true, false),
            Action::Delete => c.removed = true,
            Action::Update | Action::Archive | Action::Unarchive => {
                c.changed.extend(a.data.keys().cloned());
            }
            Action::Covering => {}
        }
    }
    let mut out: Vec<Event> = changes
        .into_iter()
        .filter_map(|((model, id), c)| {
            let kind = kind_of(model)?;
            // Made and removed since the last look: nobody needs to hear of it.
            if !wanted.iter().any(|w| w == kind) || (c.created && c.removed) {
                return None;
            }
            let (action, data) = if c.removed {
                ("remove", json!({ "id": id }))
            } else {
                // Gone or hidden since: a later look says so.
                let action = if c.created { "create" } else { "update" };
                (action, data(view, model, id)?)
            };
            Some(Event {
                sync_id: c.sync_id,
                kind,
                action,
                actor: c.actor,
                at: c.at,
                changed: if action == "update" {
                    c.changed.into_iter().collect()
                } else {
                    vec![]
                },
                data,
                origins: c.origins,
                team: team_of(view, model, id),
            })
        })
        .collect();
    out.sort_by_key(|e| e.sync_id);
    out
}
