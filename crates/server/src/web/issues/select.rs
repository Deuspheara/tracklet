//! Which issues a query asks about: the parameters lists, insights and the export share, and
//! the issues they admit.
//!
//! Owns: `ListParams`, `Scope`, `Selection`, `select`.
use super::display::{Completed, Display, Grouping};
use super::filter::{Context, Facts, Filter};
use super::present::{identifier, is_live};
use crate::error::*;
use crate::web::cache::{Entry, Times};
use crate::web::workspace::Workspace;
use model::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub const DAY_MS: i64 = 86_400_000;

/// The date a write counts from for a caller whose date is `today`: theirs within a day of the
/// server's, which covers every time zone, else the server's. A device with a wrong clock is not
/// refused, and its date is never stored.
pub fn writers_date(now_ms: i64, today: i64) -> i64 {
    let server = now_ms.div_euclid(DAY_MS);
    if today.abs_diff(server) > 1 {
        server
    } else {
        today
    }
}

/// Which part of the workflow a list shows.
#[derive(Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    All,
    /// Todo and started.
    Active,
    Backlog,
}

impl Scope {
    fn admits(self, kind: i64) -> bool {
        match self {
            Scope::All => true,
            Scope::Active => kind == STATE_TODO || kind == STATE_STARTED,
            Scope::Backlog => kind == STATE_BACKLOG,
        }
    }
}

/// Every filter narrows the list; an absent one admits everything.
#[derive(Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParams {
    pub team: Option<Uuid>,
    #[param(inline)]
    pub scope: Option<Scope>,
    pub assignee: Option<Uuid>,
    pub creator: Option<Uuid>,
    pub project: Option<Uuid>,
    pub cycle: Option<Uuid>,
    pub state: Option<Uuid>,
    /// Only the issues you follow: made, assigned, commented on or notified about.
    pub subscribed: Option<bool>,
    /// Words the title, identifier, description or a comment must contain.
    pub q: Option<String>,
    /// A filter as saved views store it, in JSON.
    pub filter: Option<String>,
    /// Display options as saved views store them, in JSON: grouping, ordering and the rest.
    pub display: Option<String>,
    /// The reader's date, as days since 1970-01-01, for filters about days.
    pub today: Option<i64>,
    /// Only these issues: ids, with commas between.
    pub ids: Option<String>,
    /// `next_cursor` of the previous page.
    pub cursor: Option<String>,
    /// 1 to 1000; 100 when absent.
    pub limit: Option<usize>,
}

impl ListParams {
    /// The filters that need only the issue row itself.
    fn admits(&self, issue: &Row) -> bool {
        let is = |wanted: Option<Uuid>, field: &str| {
            wanted.is_none_or(|id| issue.id_field(field) == Some(id))
        };
        is(self.team, "team_id")
            && is(self.assignee, "assignee_id")
            && is(self.creator, "creator_id")
            && is(self.project, "project_id")
            && is(self.cycle, "cycle_id")
            && is(self.state, "state_id")
    }
}

/// Text search over an issue and its comments.
struct Search {
    needle: String,
    /// Issues with a matching comment.
    commented: HashSet<Uuid>,
}

impl Search {
    fn new(ws: &Workspace, words: &str) -> Option<Search> {
        let needle = words.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        let commented = ws
            .entries(ModelKind::Comment)
            .filter(|c| c.plain_text().contains(&needle))
            .filter_map(|c| c.row.id_field("issue_id"))
            .collect();
        Some(Search { needle, commented })
    }

    fn matches(&self, ws: &Workspace, issue: &Entry) -> bool {
        self.commented.contains(&issue.row.id)
            || issue.row.str("title").to_lowercase().contains(&self.needle)
            || identifier(ws, &issue.row)
                .to_lowercase()
                .contains(&self.needle)
            || issue.plain_text().contains(&self.needle)
    }
}

/// One issue the query admits.
pub struct Selected<'a> {
    pub row: &'a Row,
    /// The kind of its status.
    pub kind: i64,
    /// Since when it has had that status.
    pub since: i64,
}

/// The issues a query admits, with what was read to decide.
pub struct Selection<'a> {
    pub issues: Vec<Selected<'a>>,
    pub facts: Facts,
    pub times: Arc<Times>,
}

impl ListParams {
    /// The reader's date in days: never more than a day from the server's, whatever is sent,
    /// as what is worked out from it grows with the distance.
    pub(super) fn date(&self, now_ms: i64) -> i64 {
        let server = now_ms.div_euclid(DAY_MS);
        self.today
            .map_or(server, |day| day.clamp(server - 1, server + 1))
    }
}

/// The issues the parameters admit, in no particular order. Facts a grouping needs are read
/// when `grouped_by` names it.
pub fn select<'a>(
    ws: &'a Workspace,
    params: &ListParams,
    display: &Display,
    grouped_by: &[Grouping],
) -> ApiResult<Selection<'a>> {
    let filter = match params.filter.as_deref() {
        Some(json) => Filter::parse(json).ok_or_else(|| ApiError::bad("unreadable filter"))?,
        None => Filter::default(),
    };
    let subscribed = params.subscribed == Some(true);
    let facts = if filter.needs_facts() || subscribed || grouped_by.contains(&Grouping::Milestone) {
        Facts::read(ws)
    } else {
        Facts::triage(ws)
    };
    let times = ws.issue_times();
    let state_kinds: HashMap<Uuid, i64> = ws
        .rows(ModelKind::WorkflowState)
        .map(|s| (s.id, s.int("kind")))
        .collect();
    let now_ms = ws.now_ms();
    let context = Context {
        me: ws.user_id(),
        now_ms,
        today: params.date(now_ms),
        state_kinds: &state_kinds,
        state_since: &times.since,
        facts: &facts,
    };
    let search = params.q.as_deref().and_then(|q| Search::new(ws, q));
    let scope = params.scope.unwrap_or_default();
    let only: Option<HashSet<Uuid>> = params
        .ids
        .as_deref()
        .map(|ids| ids.split(',').filter_map(|id| id.parse().ok()).collect());
    // Issues waiting in triage are listed in their queue, and elsewhere only when asked for.
    let with_waiting = filter.asks_for_triage();

    let mut issues = vec![];
    for entry in candidates(ws, params, only.as_ref()) {
        let issue = &entry.row;
        if !is_live(issue)
            || !params.admits(issue)
            || only.as_ref().is_some_and(|ids| !ids.contains(&issue.id))
            || (!with_waiting && facts.waiting.contains(&issue.id))
            || (!display.show_sub_issues && issue.id_field("parent_id").is_some())
            || (subscribed && !follows(&facts, issue, ws.user_id()))
        {
            continue;
        }
        let Some(kind) = context.kind(issue) else {
            continue;
        };
        let finished = kind >= STATE_DONE;
        let since = context.since(issue);
        if !scope.admits(kind)
            || (finished && !recent(display.completed, now_ms - since))
            || !filter.matches(issue, &context)
            || search.as_ref().is_some_and(|s| !s.matches(ws, entry))
        {
            continue;
        }
        issues.push(Selected {
            row: issue,
            kind,
            since,
        });
    }
    Ok(Selection {
        issues,
        facts,
        times,
    })
}

/// The issues worth looking at: those named, or those the narrowest filter points at, or all.
fn candidates<'a>(
    ws: &'a Workspace,
    params: &ListParams,
    only: Option<&HashSet<Uuid>>,
) -> Box<dyn Iterator<Item = &'a Entry> + 'a> {
    if let Some(ids) = only {
        let ids: Vec<Uuid> = ids.iter().copied().collect();
        let named = ids.into_iter();
        return Box::new(named.filter_map(|id| ws.entry(ModelKind::Issue, id)));
    }
    // Roughly the fewest issues first.
    let pointed = [
        ("cycle_id", params.cycle),
        ("project_id", params.project),
        ("assignee_id", params.assignee),
        ("creator_id", params.creator),
        ("state_id", params.state),
        ("team_id", params.team),
    ];
    match pointed
        .into_iter()
        .find_map(|(field, id)| Some((field, id?)))
    {
        Some((field, id)) => Box::new(ws.entries_of(ModelKind::Issue, field, id)),
        None => Box::new(ws.entries(ModelKind::Issue)),
    }
}

/// Whether `me` follows `issue`: their own choice (TRK-194), else whether they made it, have it,
/// spoke in it or were told about it.
fn follows(facts: &Facts, issue: &Row, me: Uuid) -> bool {
    let implicit = issue.id_field("creator_id") == Some(me)
        || issue.id_field("assignee_id") == Some(me)
        || facts.follows(me, issue.id, me);
    facts.following(me, issue.id, me, implicit)
}

/// Whether an issue finished `age_ms` ago is still listed.
fn recent(completed: Completed, age_ms: i64) -> bool {
    let days = age_ms / DAY_MS;
    match completed {
        Completed::All => true,
        Completed::Week => days <= 7,
        Completed::Month => days <= 30,
        Completed::None => false,
    }
}

#[cfg(test)]
mod writers_date_tests {
    use super::*;

    #[test]
    fn a_callers_own_day_is_kept_and_a_far_one_gives_way() {
        let now = 100 * DAY_MS;
        for near in [99, 100, 101] {
            assert_eq!(writers_date(now, near), near);
        }
        for far in [i64::MIN, 0, 98, 102, i64::MAX] {
            assert_eq!(writers_date(now, far), 100, "{far}");
        }
    }
}
