//! Which issues a search matches, shared by `searchIssues` and the bulk update.
//!
//! Owns: `SearchQuery`, `IssueFilter`, `matching`.
//! Must not: answer issues that are not in the given `View`.
use super::resolve::resolve_delegate;
use super::*;
use crate::api_issue_fields::Narrow;

#[derive(Deserialize, Default, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    pub workspace: Option<Uuid>,
    pub q: Option<String>,
    /// Only issues with exactly this title (ignoring case and surrounding spaces).
    pub title: Option<String>,
    pub state: Option<String>,
    pub assignee: Option<Uuid>,
    /// Only issues delegated to this agent: its id or name, "me" (the caller), or "none" for
    /// issues delegated to no agent.
    pub delegate: Option<String>,
    pub team: Option<String>,
    pub limit: Option<usize>,
    pub project: Option<String>,
    pub label: Option<String>,
    pub cycle: Option<String>,
    /// Leave out done and canceled issues.
    pub open: Option<bool>,
    /// Without descriptions and ids.
    pub brief: Option<bool>,
}

/// Whether the title, the description or a comment of `issue` contains `needle` (lower case).
fn mentions(v: &View, issue: &Row, needle: &str) -> bool {
    let says = |r: &Row, field: &str| match r.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b).to_lowercase().contains(needle),
        _ => false,
    };
    issue.str("title").to_lowercase().contains(needle)
        || says(issue, "description")
        || v.referring(ModelKind::Comment, "issue_id", issue.id)
            .iter()
            .any(|c| says(c, "body"))
}

/// What issues are searched by: the filters of `searchIssues`, shared with the bulk update so the
/// two always agree on what matches.
#[derive(Default)]
pub(crate) struct IssueFilter {
    pub q: Option<String>,
    pub title: Option<String>,
    pub state: Option<String>,
    pub assignee: Option<Uuid>,
    pub delegate: Option<String>,
    pub team: Option<String>,
    pub project: Option<String>,
    pub label: Option<String>,
    pub cycle: Option<String>,
    pub open: bool,
}

/// The live issues `f` admits, newest first. `me` is who "me" is.
pub(crate) fn matching(v: &View, me: Uuid, now_ms: i64, f: IssueFilter) -> ApiResult<Vec<&Row>> {
    let needle = f.q.as_deref().map(str::to_lowercase);
    let narrow = Narrow {
        project: f.project,
        label: f.label,
        cycle: f.cycle,
        open: f.open,
    };
    let narrowed = narrow.matcher(v, now_ms)?;
    let team = f.team.as_deref().and_then(|t| resolve_team(v, t));
    let delegate = match f.delegate.as_deref() {
        Some(d) => Some(resolve_delegate(v, d, me)?),
        None => None,
    };
    let mut hits: Vec<&Row> = v
        .unordered(ModelKind::Issue)
        .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
        .filter(|r| team.is_none_or(|t| r.id_field("team_id") == Some(t)))
        .filter(|r| {
            f.assignee
                .is_none_or(|u| r.id_field("assignee_id") == Some(u))
        })
        .filter(|r| {
            delegate
                .as_ref()
                .is_none_or(|d| d.contains(&r.id_field("delegate_agent_id")))
        })
        .filter(|r| {
            f.state.as_deref().is_none_or(|s| {
                r.id_field("state_id")
                    .and_then(|id| v.get(ModelKind::WorkflowState, id))
                    .is_some_and(|st| st.str("name").eq_ignore_ascii_case(s))
            })
        })
        .filter(|r| narrowed(r))
        .filter(|r| {
            f.title
                .as_deref()
                .is_none_or(|t| r.str("title").trim().eq_ignore_ascii_case(t.trim()))
        })
        .filter(|r| needle.as_deref().is_none_or(|n| mentions(v, r, n)))
        .collect();
    hits.sort_by(|a, b| {
        b.int("created_at")
            .cmp(&a.int("created_at"))
            .then(b.int("number").cmp(&a.int("number")))
            .then(a.id.cmp(&b.id))
    });
    Ok(hits)
}
