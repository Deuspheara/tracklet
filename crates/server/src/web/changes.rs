//! What the workspace's log says to one reader: which rows changed after a point.
//!
//! A reader hears of a row only through an action whose audience it belongs to, so no id of a row
//! it may not read is ever named. A row that moves out of its sight is logged as removed for the
//! audience it leaves (the engine writes it so). When what the reader may read changes, or too
//! much happened to list, the answer is to read everything again.
//!
//! Owns: `ChangeEvent`, `since`, `describe`, `GET /api/web/workspaces/{ws}/changes`. The event
//! stream (`events`) says the same things as they happen.
use super::cache::{Key, Snapshot};
use super::common::ErrorBody;
use super::workspace::Workspace;
use crate::{error::*, state::AppState};
use axum::{Json, extract::Query};
use model::{ModelKind, meta};
use protocol::{Action, SyncAction};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use sync_server::{Principal, Store, authz};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// More log entries than this after a point: reading everything again is cheaper.
const SCAN_MAX: usize = 2_000;
/// The most rows of one kind named; a kind with more is listed without ids.
const IDS_MAX: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Serialize, ToSchema)]
pub struct ChangeEvent {
    /// Names of the changed row kinds, such as `issue` or `comment`.
    pub models: Vec<String>,
    /// Everything up to this point of the log is covered: ask again from here.
    pub cursor: i64,
    /// Too much changed to list, or what you may read did: read everything again.
    pub resync: bool,
    /// The rows of each kind that were made or changed. A kind in `models` that is in neither
    /// `changed` nor `removed` has too many to name: any of its rows may have changed.
    pub changed: BTreeMap<String, Vec<Uuid>>,
    /// The rows of each kind that are gone, or that you may no longer read.
    pub removed: BTreeMap<String, Vec<Uuid>>,
    /// The issues whose pages these rows show on: changed issues, their parents and relatives,
    /// and those whose comments, files and the like changed. Absent when not all of them can be
    /// told: any issue's page may be one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issues: Option<Vec<Uuid>>,
    /// The fields written of each issue that was only changed, by its id: not of one made,
    /// removed or no longer readable, whose whole row is news. What shows nothing of those
    /// fields can keep what it has.
    pub fields: BTreeMap<Uuid, BTreeSet<String>>,
}

impl ChangeEvent {
    pub fn everything(cursor: i64) -> ChangeEvent {
        ChangeEvent {
            cursor,
            resync: true,
            ..ChangeEvent::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.resync && self.models.is_empty()
    }
}

/// Whether one of `actions` changes which rows `reader` may read.
pub fn changes_access(actions: &[SyncAction], reader: &Principal) -> bool {
    actions.iter().any(|a| {
        a.action == Action::Covering
            && a.data.get("user_id").and_then(model::Value::as_id) == Some(reader.user_id)
    })
}

/// What `actions` tell `reader`, with rows looked up in `now` to find their issues.
pub fn describe(
    actions: &[SyncAction],
    reader: &Principal,
    now: &Snapshot,
    cursor: i64,
) -> ChangeEvent {
    // The last thing the reader heard of a row is what became of it.
    let mut rows: HashMap<(ModelKind, Uuid), bool> = HashMap::new();
    for a in actions {
        // An access change names a person, not a row.
        if a.action == Action::Covering || !authz::can_read(reader, &a.groups) {
            continue;
        }
        let left = !a.row_groups.is_empty() && !authz::can_read(reader, &a.row_groups);
        rows.insert((a.model, a.model_id), a.action == Action::Delete || left);
    }

    // The pages these show on. An issue taken from its parent leaves no trace of which it was.
    let mut every_issue_known = !actions.iter().any(|a| {
        a.model == ModelKind::Issue
            && a.action == Action::Update
            && a.data.contains_key("parent_id")
            && authz::can_read(reader, &a.groups)
    });
    let mut kinds: BTreeMap<&str, (BTreeSet<Uuid>, BTreeSet<Uuid>)> = BTreeMap::new();
    let mut named = BTreeSet::new();
    for (&(model, id), &removed) in &rows {
        let kind = kinds.entry(model.name()).or_default();
        if removed { &mut kind.1 } else { &mut kind.0 }.insert(id);

        let row = now.entry(model, id).filter(|_| !removed).map(|e| &e.row);
        if model == ModelKind::Issue {
            named.insert(id);
            named.extend(row.and_then(|r| r.id_field("parent_id")));
        } else if belongs_to_issues(model) {
            match row {
                Some(row) => named.extend(
                    ["issue_id", "related_issue_id"]
                        .iter()
                        .filter_map(|field| row.id_field(field)),
                ),
                None => every_issue_known = false,
            }
        }
    }
    // A related issue's page shows this one's title and state.
    let changed_issues = rows.keys().filter(|(model, _)| *model == ModelKind::Issue);
    let relatives: Vec<Uuid> = changed_issues
        .flat_map(|&(_, issue)| {
            [
                ("issue_id", "related_issue_id"),
                ("related_issue_id", "issue_id"),
            ]
            .into_iter()
            .flat_map(move |(this, other)| {
                now.matching(ModelKind::IssueRelation, this, Key::Id(issue))
                    .filter_map(move |e| e.row.id_field(other))
            })
        })
        .filter(|other| !rows.contains_key(&(ModelKind::Issue, *other)))
        .collect();
    named.extend(relatives);
    // Of those, the ones the reader was told of, or may read: no other id is said.
    named.retain(|issue| {
        rows.contains_key(&(ModelKind::Issue, *issue))
            || now
                .entry(ModelKind::Issue, *issue)
                .is_some_and(|i| authz::can_read(reader, &i.row.groups))
    });

    let mut event = ChangeEvent {
        cursor,
        fields: written(actions, reader, &rows),
        ..ChangeEvent::default()
    };
    for (name, (changed, removed)) in kinds {
        event.models.push(name.to_string());
        if changed.len() + removed.len() > IDS_MAX {
            continue;
        }
        for (list, ids) in [(&mut event.changed, changed), (&mut event.removed, removed)] {
            if !ids.is_empty() {
                list.insert(name.to_string(), ids.into_iter().collect());
            }
        }
    }
    event.issues =
        (every_issue_known && named.len() <= IDS_MAX).then(|| named.into_iter().collect());
    event
}

/// The fields written of the issues in `rows` that were only changed. One that was made, removed
/// or logged as anything but a change is left out, as is every issue when there are too many to
/// name.
fn written(
    actions: &[SyncAction],
    reader: &Principal,
    rows: &HashMap<(ModelKind, Uuid), bool>,
) -> BTreeMap<Uuid, BTreeSet<String>> {
    let mut fields: BTreeMap<Uuid, BTreeSet<String>> = BTreeMap::new();
    let mut whole: HashSet<Uuid> = HashSet::new();
    for a in actions {
        if a.model != ModelKind::Issue || !authz::can_read(reader, &a.groups) {
            continue;
        }
        if a.action == Action::Update {
            let of = fields.entry(a.model_id).or_default();
            of.extend(a.data.keys().cloned());
        } else {
            whole.insert(a.model_id);
        }
    }
    fields
        .retain(|id, _| !whole.contains(id) && rows.get(&(ModelKind::Issue, *id)) == Some(&false));
    if fields.len() > IDS_MAX {
        fields.clear();
    }
    fields
}

/// Whether a change of such a row shows on an issue. A notification is news of one, not a part.
fn belongs_to_issues(model: ModelKind) -> bool {
    !matches!(model, ModelKind::Notification) && meta(model).field("issue_id").is_some()
}

/// What happened after `from`, up to `to`, as `reader` may know it.
pub async fn since(
    st: &AppState,
    reader: &Principal,
    from: i64,
    to: i64,
) -> ApiResult<ChangeEvent> {
    let ws = reader.workspace_id;
    // A point ahead of the log belongs to another copy of the database.
    if from > to || from < st.store.min_retained(ws).await? {
        return Ok(ChangeEvent::everything(to));
    }
    let actions = st.store.actions(ws, from, to, SCAN_MAX + 1).await?;
    if actions.len() > SCAN_MAX || changes_access(&actions, reader) {
        return Ok(ChangeEvent::everything(to));
    }
    let now = st.web.cache.current(&st.store, ws).await?;
    Ok(describe(&actions, reader, &now, to))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Since {
    /// The `cursor` of the last answer or event.
    since: i64,
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(changes))
}

/// What changed after a point, for an app that was away.
#[utoipa::path(get, path = "/workspaces/{ws}/changes", operation_id = "listChanges",
    params(("ws" = Uuid, Path), Since),
    responses((status = 200, body = ChangeEvent), (status = 401, body = ErrorBody)))]
async fn changes(ws: Workspace, Query(q): Query<Since>) -> ApiResult<Json<ChangeEvent>> {
    let st = ws.state();
    let last = st.store.last_sync_id(ws.id()).await?;
    Ok(Json(since(st, ws.principal(), q.since, last).await?))
}
