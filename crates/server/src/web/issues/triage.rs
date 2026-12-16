//! A team's triage queue and the ways an issue leaves it.
//!
//! What is filed from outside a team that has triage on waits there until someone accepts it,
//! declines it, calls it a duplicate or puts it off; each may say why. The rules are the
//! desktop's.
//! Owns: the triage handlers.
use super::comments::new_comment;
use super::detail::{IssuePath, detail};
use super::dto::*;
use super::present::{self, Presenter, is_live};
use super::relations::relate;
use crate::error::*;
use crate::web::common::ErrorBody;
use crate::web::rich::Line;
use crate::web::workspace::Workspace;
use axum::{
    Json,
    extract::{Path, Query},
};
use model::*;
use protocol::Op;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;
/// Longest an issue can be put off.
const SNOOZE_DAYS_MAX: i64 = 365;

#[derive(Serialize, ToSchema)]
pub struct Waiting {
    pub issue: IssueSummary,
    /// Hidden from the queue until then, when that is still ahead.
    pub snoozed_until: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct TriageQueue {
    /// Whether the team has triage on; its queue is empty otherwise.
    pub enabled: bool,
    /// An issue needs a priority before it may leave.
    pub require_priority: bool,
    /// Newest first.
    pub waiting: Vec<Waiting>,
    /// How many are put off and not listed.
    pub snoozed: usize,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct QueueParams {
    /// List the issues put off too.
    #[serde(default)]
    pub snoozed: bool,
}

#[derive(Deserialize)]
pub struct TeamPath {
    pub team: Uuid,
}

/// The issues in `team`'s queue, each with until when it is put off, if that is still ahead.
pub(in crate::web) fn queued(
    ws: &Workspace,
    team: Uuid,
) -> impl Iterator<Item = (&Row, Option<i64>)> {
    let now = ws.now_ms();
    ws.rows_of(ModelKind::IssueTriage, "team_id", team)
        .filter_map(move |mark| {
            let issue = ws
                .row(ModelKind::Issue, mark.id_field("issue_id")?)
                .filter(|i| is_live(i) && i.id_field("team_id") == Some(team))?;
            let until = mark.get("snoozed_until").and_then(Value::as_int);
            Some((issue, until.filter(|until| *until > now)))
        })
}

/// The teams with triage on, each with how many issues wait in its queue and are not put off.
pub fn waiting_counts(ws: &Workspace) -> BTreeMap<Uuid, usize> {
    ws.rows(ModelKind::TeamTriage)
        .filter(|r| r.get("enabled") == Some(&Value::Bool(true)))
        .filter_map(|r| r.id_field("team_id"))
        .filter(|team| ws.row(ModelKind::Team, *team).is_some())
        .map(|team| {
            let waiting = queued(ws, team).filter(|(_, put_off)| put_off.is_none());
            (team, waiting.count())
        })
        .collect()
}

/// The issues waiting to be looked at.
#[utoipa::path(get, path = "/workspaces/{ws}/teams/{team}/triage", operation_id = "listTriage",
    params(("ws" = Uuid, Path), ("team" = Uuid, Path), QueueParams),
    responses((status = 200, body = TriageQueue), (status = 404, body = ErrorBody)))]
pub async fn list_triage(
    ws: Workspace,
    Path(p): Path<TeamPath>,
    Query(q): Query<QueueParams>,
) -> ApiResult<Json<TriageQueue>> {
    ws.row(ModelKind::Team, p.team)
        .ok_or_else(|| ApiError::not_found("team not found"))?;
    let rule = ws.row(ModelKind::TeamTriage, team_triage_id(p.team));
    let flag = |name: &str| rule.is_some_and(|r| r.get(name) == Some(&Value::Bool(true)));
    let (enabled, require_priority) = (flag("enabled"), flag("require_priority"));
    let presenter = Presenter::new(&ws);
    let mut snoozed = 0;
    let mut waiting: Vec<Waiting> = queued(&ws, p.team)
        .filter(|_| enabled)
        .filter_map(|(issue, snoozed_until)| {
            if snoozed_until.is_some() {
                snoozed += 1;
                if !q.snoozed {
                    return None;
                }
            }
            Some(Waiting {
                issue: presenter.summary(issue),
                snoozed_until,
            })
        })
        .collect();
    waiting.sort_by_key(|w| (-w.issue.created_at, -w.issue.number));
    Ok(Json(TriageQueue {
        enabled,
        require_priority,
        waiting,
        snoozed,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Verdict {
    /// Into the team's work: out of the backlog or canceled, to its first "todo".
    Accept,
    /// Canceled.
    Decline,
    /// Closed as a duplicate of `original` (an id or an identifier).
    Duplicate { original: String },
    /// Stays, hidden for some days.
    Snooze { days: i64 },
}

#[derive(Deserialize, ToSchema)]
pub struct TriageDecision {
    #[serde(flatten)]
    pub verdict: Verdict,
    /// Why, added as a comment.
    #[serde(default)]
    pub comment: Vec<Line>,
}

/// Decide about an issue waiting in triage.
#[utoipa::path(post, path = "/workspaces/{ws}/issues/{issue}/triage", operation_id = "triageIssue",
    params(("ws" = Uuid, Path), ("issue" = String, Path)),
    request_body = TriageDecision,
    responses((status = 200, body = IssueDetail), (status = 400, body = ErrorBody), (status = 404, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn triage_issue(
    mut ws: Workspace,
    Path(p): Path<IssuePath>,
    Json(b): Json<TriageDecision>,
) -> ApiResult<Json<IssueDetail>> {
    let issue = present::find(&ws, &p.issue)?.clone();
    let team = issue.id_field("team_id").unwrap_or_default();
    let mark = issue_triage_id(issue.id);
    if ws.row(ModelKind::IssueTriage, mark).is_none() {
        return Err(ApiError::bad("the issue is not waiting in triage"));
    }
    // Putting it off keeps it in the queue; everything else makes it leave.
    let leaves = !matches!(b.verdict, Verdict::Snooze { .. });
    let wants_priority = ws
        .row(ModelKind::TeamTriage, team_triage_id(team))
        .is_some_and(|r| r.get("require_priority") == Some(&Value::Bool(true)));
    if leaves && wants_priority && issue.int("priority") == 0 {
        return Err(ApiError::bad("set a priority before it leaves triage"));
    }
    let mut ops = vec![];
    if b.comment.iter().any(|l| !l.spans.is_empty()) {
        let id = ws.new_id();
        ops.push(new_comment(&ws, &issue, id, &b.comment, None)?);
    }
    let leave = Op::Delete {
        model: ModelKind::IssueTriage,
        id: mark,
    };
    match b.verdict {
        Verdict::Accept | Verdict::Decline => {
            let accept = matches!(b.verdict, Verdict::Accept);
            ops.push(leave);
            if let Some(state) = verdict_state(&ws, &issue, accept) {
                ops.push(Op::Update {
                    model: ModelKind::Issue,
                    id: issue.id,
                    fields: Fields::from([("state_id".to_string(), Value::Id(state))]),
                });
            }
        }
        Verdict::Duplicate { original } => {
            let original = present::find(&ws, &original)?.id;
            // Relating takes it out of the queue and closes it.
            ops.extend(relate(&ws, RelationKind::DuplicateOf, issue.id, original)?);
        }
        Verdict::Snooze { days } => {
            if !(1..=SNOOZE_DAYS_MAX).contains(&days) {
                return Err(ApiError::bad("snooze for 1 to 365 days"));
            }
            let until = ws.now_ms() + days * DAY_MS;
            ops.push(Op::Update {
                model: ModelKind::IssueTriage,
                id: mark,
                fields: Fields::from([("snoozed_until".to_string(), Value::Int(until))]),
            });
        }
    }
    ws.write(ops).await?;
    Ok(Json(detail(&ws, present::find(&ws, &p.issue)?).await))
}

/// The status an accepted or declined issue moves to; none when the one it has will do.
fn verdict_state(ws: &Workspace, issue: &Row, accept: bool) -> Option<Uuid> {
    let team = issue.id_field("team_id")?;
    let now = issue.id_field("state_id")?;
    let kind = ws.row(ModelKind::WorkflowState, now)?.int("kind");
    let wanted = if accept {
        // Only the backlog and canceled are left behind by accepting.
        (kind == STATE_BACKLOG || kind == STATE_CANCELED).then_some(STATE_TODO)?
    } else {
        (kind != STATE_CANCELED).then_some(STATE_CANCELED)?
    };
    ws.rows_of(ModelKind::WorkflowState, "team_id", team)
        .filter(|s| s.int("kind") == wanted && !s.str("name").eq_ignore_ascii_case("duplicate"))
        .min_by_key(|s| s.str("position"))
        .map(|s| s.id)
}
