//! One list of who did what on the issues you may read, newest first, saying which changes an
//! agent made and which can be taken back (TRK-442).
//!
//! Owns: `GET /api/web/workspaces/{ws}/journal`, `POST .../journal/{entry}/undo` (`undo`).
//! Depends on: `change_authors` (who was behind a change).
//! Not allowed: a line about a row the reader may not read.
mod touched;
mod undo;

use super::common::ErrorBody;
use super::issues::dto::{Activity, IssueLink};
use super::issues::history;
use super::issues::present;
use super::rich;
use super::workspace::Workspace;
use crate::ai::signature::{self, Signature, Signed};
use crate::change_authors::{self, Author};
use crate::{error::*, state::AppState};
use axum::{Json, extract::Query};
use model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Entries of a page when none is asked for, and the most that may be.
const PAGE: usize = 50;
const PAGE_MAX: usize = 100;
/// Longest preview of a comment, in characters.
const PREVIEW: usize = 160;

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    #[default]
    All,
    People,
    Agents,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Asked {
    /// The `next_cursor` of the page before.
    cursor: Option<String>,
    limit: Option<usize>,
    #[param(inline)]
    who: Option<Who>,
    /// Only the issues you made or have.
    #[serde(default)]
    mine: bool,
    /// Only this issue.
    issue: Option<Uuid>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Created,
    Change,
    Comment,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    Person,
    Agent,
    Connector,
    Tracklet,
}

#[derive(Serialize, ToSchema)]
pub struct Actor {
    /// The account the change is recorded under: for an agent, the person it acted for.
    pub id: Uuid,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ActorType,
}

/// Why an entry cannot be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The value is no longer the one this entry set.
    ChangedSince,
    /// Someone else has worked on the issue since.
    TouchedByOthers,
    /// Nothing can take this back: a comment, a connector's change, a person's new issue.
    NotReversible,
    /// Only the person the agent acted for, or an admin.
    NoRight,
}

#[derive(Serialize, ToSchema)]
pub struct CanUndo {
    pub can: bool,
    pub why: Option<Why>,
}

#[derive(Serialize, ToSchema)]
pub struct Entry {
    /// The change's or the comment's id; the issue's for `created`.
    pub id: Uuid,
    pub at: i64,
    pub kind: EntryKind,
    pub actor: Actor,
    /// The key or app an agent came through, told to its owner and to admins.
    pub via: Option<String>,
    /// The agent's call behind the line: lines of one action share it.
    pub call_id: Option<Uuid>,
    /// The agent's session the call was made in.
    pub run_id: Option<Uuid>,
    /// Who prepared and who validated an agent's line; `null` when that was not recorded.
    pub signature: Option<Signature>,
    pub issue: IssueLink,
    pub change: Option<Activity>,
    /// The comment's first words.
    pub comment: Option<String>,
    pub undo: CanUndo,
}

#[derive(Serialize, ToSchema)]
pub struct Page {
    pub items: Vec<Entry>,
    /// Absent on the last page.
    pub next_cursor: Option<String>,
}

/// A row that makes a line, before anything costly is worked out.
#[derive(Clone, Copy)]
struct Line<'a> {
    at: i64,
    row: &'a Row,
    issue: &'a Row,
    kind: EntryKind,
}

impl Line<'_> {
    fn actor(&self) -> Uuid {
        let field = match self.kind {
            EntryKind::Created => "creator_id",
            EntryKind::Change => "actor_id",
            EntryKind::Comment => "author_id",
        };
        self.row.id_field(field).unwrap_or_default()
    }
}

/// Whether someone else has worked on the new issue `issue`, so that it is not thrown away.
pub(crate) async fn created_then_touched(st: &AppState, ws: Uuid, issue: &Row) -> ApiResult<bool> {
    let rows = st.web.cache.current(&st.store, ws).await?;
    Ok(touched::created_then_touched(&rows, issue))
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(journal))
        .merge(undo::routes())
}

fn actor_type(ws: &Workspace, actor: Uuid, through_agent: bool) -> ActorType {
    if actor == automation_actor_id(ws.id()) {
        ActorType::Tracklet
    } else if connector_actor_name(ws.id(), actor).is_some() {
        ActorType::Connector
    } else if through_agent
        || ws
            .row(ModelKind::User, actor)
            .is_some_and(|u| u.int("kind") == USER_AGENT)
    {
        ActorType::Agent
    } else {
        ActorType::Person
    }
}

/// Every line the reader may see that `asked` is about, newest first.
fn lines<'a>(ws: &'a Workspace, asked: &Asked) -> Vec<Line<'a>> {
    let me = Some(ws.user_id());
    let wanted = |issue: &Row| {
        !present::is_deleted(ws, issue.id)
            && asked.issue.is_none_or(|id| id == issue.id)
            && (!asked.mine
                || issue.id_field("assignee_id") == me
                || issue.id_field("creator_id") == me)
    };
    let created = ws
        .rows(ModelKind::Issue)
        .filter(|i| wanted(i))
        .map(|i| Line {
            at: i.int("created_at"),
            row: i,
            issue: i,
            kind: EntryKind::Created,
        });
    let on = |kind: EntryKind, row: &'a Row| {
        let issue = ws.row(ModelKind::Issue, row.id_field("issue_id")?)?;
        wanted(issue).then(|| Line {
            at: row.int("created_at"),
            row,
            issue,
            kind,
        })
    };
    let changes = ws
        .rows(ModelKind::IssueHistory)
        .filter_map(|r| on(EntryKind::Change, r));
    let comments = ws
        .rows(ModelKind::Comment)
        // A comment by someone blocked is not worth a line saying it is hidden.
        .filter(|r| !ws.hides(r.model, r.id))
        .filter_map(|r| on(EntryKind::Comment, r));
    created.chain(changes).chain(comments).collect()
}

/// `at:id`, as `next_cursor` gives it.
fn after(cursor: &str) -> Option<(i64, Uuid)> {
    let (at, id) = cursor.split_once(':')?;
    Some((at.parse().ok()?, id.parse().ok()?))
}

/// The first `limit + 1` of `lines` that `who` asks for, with who was behind them.
async fn take<'a>(
    ws: &Workspace,
    lines: &[Line<'a>],
    who: Who,
    limit: usize,
) -> ApiResult<(Vec<Line<'a>>, HashMap<Uuid, Author>)> {
    let st = ws.state();
    // Filtering on who needs every author; otherwise only those of the page are asked for.
    let mut authors = match who {
        Who::All => HashMap::new(),
        _ => change_authors::of_rows(st, ws.id(), None).await?,
    };
    let mut taken = Vec::new();
    for chunk in lines.chunks(limit * 2) {
        if who == Who::All {
            let ids: Vec<Uuid> = chunk.iter().map(|l| l.row.id).collect();
            authors.extend(change_authors::of_rows(st, ws.id(), Some(&ids)).await?);
        }
        for line in chunk {
            // What a forge did is told on the issue; here only what an agent linked.
            let field = line.row.str("field");
            if (field == GIT_HISTORY_FIELD || field == EXTERNAL_HISTORY_FIELD)
                && !authors.contains_key(&line.row.id)
            {
                continue;
            }
            let kind = actor_type(ws, line.actor(), authors.contains_key(&line.row.id));
            let asked = match who {
                Who::All => true,
                Who::People => kind == ActorType::Person,
                Who::Agents => kind == ActorType::Agent,
            };
            if asked {
                taken.push(*line);
                if taken.len() > limit {
                    return Ok((taken, authors));
                }
            }
        }
    }
    Ok((taken, authors))
}

/// Changes, comments and new issues, newest first, a page at a time.
#[utoipa::path(get, path = "/workspaces/{ws}/journal", operation_id = "getJournal",
    params(("ws" = Uuid, Path), Asked),
    responses((status = 200, body = Page), (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody)))]
async fn journal(ws: Workspace, Query(asked): Query<Asked>) -> ApiResult<Json<Page>> {
    let before = match &asked.cursor {
        Some(c) => Some(after(c).ok_or_else(|| ApiError::bad("unknown cursor"))?),
        None => None,
    };
    let limit = asked.limit.unwrap_or(PAGE).clamp(1, PAGE_MAX);
    let mut all = lines(&ws, &asked);
    if let Some(before) = before {
        all.retain(|l| (l.at, l.row.id) < before);
    }
    all.sort_unstable_by_key(|l| std::cmp::Reverse((l.at, l.row.id)));
    let (mut page, authors) = take(&ws, &all, asked.who.unwrap_or_default(), limit).await?;
    let more = page.len() > limit;
    page.truncate(limit);
    let next_cursor = page
        .last()
        .filter(|_| more)
        .map(|l| format!("{}:{}", l.at, l.row.id));
    let calls: Vec<Uuid> = page
        .iter()
        .filter_map(|l| authors.get(&l.row.id)?.call)
        .collect();
    let signed = signature::of_calls(&ws.state().pg, ws.id(), &calls).await?;
    let items = page
        .iter()
        .map(|line| {
            entry(
                &ws,
                ws.every_row(),
                line,
                authors.get(&line.row.id),
                &signed,
            )
        })
        .collect();
    Ok(Json(Page { items, next_cursor }))
}

/// The signature of one row `actor` is recorded on, as this reader may hear it.
fn signature_of(
    ws: &Workspace,
    actor: Uuid,
    author: Option<&Author>,
    signed: &HashMap<Uuid, Signed>,
) -> Option<Signature> {
    let author = author?;
    let mine = actor == ws.user_id() || ws.role() >= ROLE_ADMIN;
    match (author.call.and_then(|id| signed.get(&id)), author.call) {
        (Some(s), _) => Some(s.told(mine || s.on_behalf_of == ws.user_id())),
        // A call that says nothing of itself: nothing is made up.
        (None, Some(_)) => None,
        (None, None) => Some(signature::of_key(
            author.app,
            author.via.clone().filter(|_| mine),
            Some(history::actor_name(ws, actor)),
        )),
    }
}

/// The signatures of `rows`, each with the account it is recorded on: the same words as in the
/// journal, for a page that shows the rows elsewhere. The reader must be allowed to see them.
pub(in crate::web) async fn signatures(
    ws: &Workspace,
    rows: &[(Uuid, Uuid)],
) -> sqlx::Result<HashMap<Uuid, Signature>> {
    let ids: Vec<Uuid> = rows.iter().map(|(id, _)| *id).collect();
    let st = ws.beside_rows();
    let authors = change_authors::of_rows(st, ws.id(), Some(&ids)).await?;
    let calls: Vec<Uuid> = authors.values().filter_map(|a| a.call).collect();
    let signed = signature::of_calls(&st.pg, ws.id(), &calls).await?;
    Ok(rows
        .iter()
        .filter_map(|&(id, actor)| Some((id, signature_of(ws, actor, authors.get(&id), &signed)?)))
        .collect())
}

fn entry(
    ws: &Workspace,
    rows: &super::cache::Snapshot,
    line: &Line<'_>,
    author: Option<&Author>,
    signed: &HashMap<Uuid, Signed>,
) -> Entry {
    let actor = line.actor();
    let comment = (line.kind == EntryKind::Comment).then(|| {
        let text = rich::read(present::stored(line.row, "body"))
            .iter()
            .flat_map(|l| &l.spans)
            .map(|span| span.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        text.chars().take(PREVIEW).collect::<String>()
    });
    let mine = actor == ws.user_id() || ws.role() >= ROLE_ADMIN;
    let why = undo::refusal(ws, rows, line, author.is_some()).err();
    let call_id = author.and_then(|a| a.call);
    let of_call = call_id.and_then(|id| signed.get(&id));
    let signature = signature_of(ws, actor, author, signed);
    Entry {
        id: line.row.id,
        at: line.at,
        kind: line.kind,
        actor: Actor {
            id: actor,
            name: history::actor_name(ws, actor),
            kind: actor_type(ws, actor, author.is_some()),
        },
        via: author.filter(|_| mine).and_then(|a| a.via.clone()),
        call_id,
        run_id: of_call.and_then(|s| s.run),
        signature,
        issue: present::link(ws, line.issue),
        change: (line.kind == EntryKind::Change).then(|| history::entry(ws, line.row)),
        comment,
        undo: CanUndo {
            can: why.is_none(),
            why,
        },
    }
}
