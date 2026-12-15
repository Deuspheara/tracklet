//! `GET issues`: the issues that match, grouped, ordered and cut into pages.
//!
//! Owns: the list handler and its parameters.
use super::display::{Display, OrderBy};
use super::dto::*;
use super::group::{Grouper, Heading};
use super::present::Presenter;
use super::query::{Place, Primary, Rank, SortKey, Values, paginate};
use super::select::{ListParams, select};
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::workspace::Workspace;
use axum::{Json, extract::Query};
use model::*;
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

const PAGE: usize = 100;
/// As many as a board shows, so that the web reads a scrolled list again in one request.
const PAGE_MAX: usize = 1000;
/// How far a chain of parents is followed in a nested list.
const DEPTH_MAX: usize = 8;

/// An issue that belongs to the list, with its headings and its own place under them.
struct Listed<'a> {
    row: &'a Row,
    group: Option<Heading>,
    part: Option<Heading>,
    place: Place,
}

impl Listed<'_> {
    fn ranks(&self) -> (Rank, Rank) {
        let rank = |h: &Option<Heading>| h.as_ref().map(|h| h.rank.clone()).unwrap_or_default();
        (rank(&self.group), rank(&self.part))
    }
}

/// Issues that match, a page at a time, with the headings of the whole result.
#[utoipa::path(get, path = "/workspaces/{ws}/issues", operation_id = "listIssues",
    params(("ws" = Uuid, Path), ListParams),
    responses((status = 200, body = IssuePage), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody)))]
pub async fn list_issues(
    ws: Workspace,
    Query(params): Query<ListParams>,
) -> ApiResult<Json<IssuePage>> {
    let after = match params.cursor.as_deref() {
        Some(c) => Some(SortKey::from_cursor(c).ok_or_else(|| ApiError::bad("unknown cursor"))?),
        None => None,
    };
    let display = Display::parse(params.display.as_deref());
    let selection = select(&ws, &params, &display, &[display.grouping, display.parts()])?;
    let grouper = Grouper::new(&ws, &selection.facts);
    let listed: Vec<Listed> = selection
        .issues
        .iter()
        .map(|selected| {
            let issue = selected.row;
            let values = Values {
                priority: issue.int("priority"),
                created_at: issue.int("created_at"),
                updated_at: selection
                    .times
                    .updated
                    .get(&issue.id)
                    .copied()
                    .unwrap_or_else(|| issue.int("created_at")),
                state_since: selected.since,
                due: issue.get("due_date").and_then(Value::as_int),
                title: issue.str("title"),
                sort_key: issue.str("sort_key"),
            };
            let by_end = selected.kind >= STATE_DONE && display.completed_recency;
            let primary = if by_end {
                Primary::of(OrderBy::TimeInStatus, true, &values)
            } else {
                Primary::of(display.ordering, display.descending, &values)
            };
            Listed {
                row: issue,
                group: grouper.heading(display.grouping, issue),
                part: grouper.heading(display.parts(), issue),
                place: Place {
                    finished: by_end,
                    primary,
                    tie: values.sort_key.to_string(),
                    id: issue.id,
                },
            }
        })
        .collect();

    let mut groups = Groups::default();
    if display.show_empty_groups {
        for heading in grouper.every(display.grouping, params.team) {
            groups.add(&heading, None, 0);
        }
    }
    for item in &listed {
        if let Some(group) = &item.group {
            groups.add(group, item.part.as_ref(), 1);
        }
    }
    let total = listed.len();
    let keys = sort_keys(&listed, display.nested);
    let found: Vec<(SortKey, &Row)> = keys.into_iter().zip(listed.iter().map(|l| l.row)).collect();
    let limit = params.limit.unwrap_or(PAGE).clamp(1, PAGE_MAX);
    let (page, next_cursor) = paginate(found, after.as_ref(), limit);
    let presenter = Presenter::new(&ws);
    Ok(Json(IssuePage {
        items: page.into_iter().map(|r| presenter.summary(r)).collect(),
        groups: groups.finish(),
        total,
        next_cursor,
    }))
}

/// Where each issue stands. In a nested list a sub-issue takes the place of its parent, when the
/// parent is listed under the same headings, and comes right after it.
fn sort_keys(listed: &[Listed], nested: bool) -> Vec<SortKey> {
    let by_id: HashMap<Uuid, &Listed> = if nested {
        listed.iter().map(|l| (l.row.id, l)).collect()
    } else {
        HashMap::new()
    };
    listed
        .iter()
        .map(|item| {
            let (group, part) = item.ranks();
            let mut path = vec![item.place.clone()];
            let mut at = item;
            while path.len() < DEPTH_MAX
                && let Some(parent) = at
                    .row
                    .id_field("parent_id")
                    .and_then(|p| by_id.get(&p))
                    .filter(|p| p.ranks() == (group.clone(), part.clone()))
            {
                path.push(parent.place.clone());
                at = parent;
            }
            path.reverse();
            SortKey { group, part, path }
        })
        .collect()
}

/// The headings of a result and how many issues are under each.
#[derive(Default)]
struct Groups(BTreeMap<Rank, (IssueGroup, BTreeMap<Rank, IssueGroup>)>);

impl Groups {
    fn add(&mut self, heading: &Heading, part: Option<&Heading>, count: usize) {
        let (group, parts) = self
            .0
            .entry(heading.rank.clone())
            .or_insert_with(|| (empty(heading), BTreeMap::new()));
        tally(group, heading, count);
        if let Some(part) = part {
            let under = parts
                .entry(part.rank.clone())
                .or_insert_with(|| empty(part));
            tally(under, part, count);
        }
    }

    fn finish(self) -> Vec<IssueGroup> {
        self.0
            .into_values()
            .map(|(group, parts)| IssueGroup {
                parts: parts.into_values().collect(),
                ..group
            })
            .collect()
    }
}

fn empty(heading: &Heading) -> IssueGroup {
    IssueGroup {
        key: heading.rank.key.clone(),
        name: heading.name.clone(),
        value: heading.value.clone(),
        kind: heading.status.as_ref().map(|s| s.0),
        color: heading.status.as_ref().map(|s| s.1.clone()),
        state_ids: vec![],
        count: 0,
        parts: vec![],
    }
}

fn tally(group: &mut IssueGroup, heading: &Heading, count: usize) {
    group.count += count;
    if let Some((_, _, state)) = &heading.status
        && !group.state_ids.contains(state)
    {
        group.state_ids.push(*state);
    }
}
