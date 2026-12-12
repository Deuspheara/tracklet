//! How issues and their code links are written in answers.
//!
//! Owns: `identifier`, `code_links_json`, `issue_json`.
//! Must not: read anything that is not in the given `View`.
use super::*;
use crate::api_planning::format_day;

pub(crate) fn identifier(v: &View, r: &Row) -> String {
    let team = r
        .id_field("team_id")
        .and_then(|t| v.get(ModelKind::Team, t));
    format!("{}-{}", team.map_or("?", |t| t.str("key")), r.int("number"))
}

/// The pull and merge requests, branches and commits linked to `issue`, oldest first: GitHub's
/// (`GitLink`) and GitLab's (`ExternalLink`). Other products' links (Sentry's issues) are not code.
pub(crate) fn code_links_json(v: &View, issue: Uuid) -> Vec<J> {
    let mut rows: Vec<&Row> = v
        .of(ModelKind::GitLink)
        .chain(
            v.of(ModelKind::ExternalLink)
                .filter(|l| (GIT_PULL_REQUEST..=GIT_COMMIT).contains(&l.int("kind"))),
        )
        .filter(|l| l.id_field("issue_id") == Some(issue))
        .collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    rows.into_iter()
        .map(|l| {
            let forge = match l.model {
                ModelKind::GitLink => "github",
                _ => l.str("provider"),
            };
            let kind = match l.int("kind") {
                GIT_BRANCH => "branch",
                GIT_COMMIT => "commit",
                _ => "pull_request",
            };
            let state = match l.int("state") {
                GIT_DRAFT => "draft",
                GIT_MERGED => "merged",
                GIT_CLOSED => "closed",
                _ => "open",
            };
            json!({
                "forge": forge,
                "kind": kind,
                "repository": l.str("repo"),
                "number": l.int("number"),
                "reference": l.str("reference"),
                "title": l.str("title"),
                "state": state,
                "url": l.str("url"),
            })
        })
        .collect()
}

pub(crate) fn issue_json(v: &View, r: &Row) -> J {
    let state = r
        .id_field("state_id")
        .and_then(|s| v.get(ModelKind::WorkflowState, s));
    let desc = match r.get("description") {
        Some(Value::Bytes(b)) => markdown::markdown_of(b),
        _ => String::new(),
    };
    let name_of = |m: ModelKind, id: Option<Uuid>| {
        id.and_then(|id| v.get(m, id))
            .map(|x| x.str("name").to_string())
    };
    let labels: Vec<String> = r
        .ids("label_ids")
        .iter()
        .filter_map(|l| name_of(ModelKind::Label, Some(*l)))
        .collect();
    let milestone = v
        .get(ModelKind::IssueMilestone, issue_milestone_id(r.id))
        .and_then(|l| l.id_field("milestone_id"));
    let cycle = r
        .id_field("cycle_id")
        .and_then(|c| v.get(ModelKind::Cycle, c))
        .map(|c| json!({"number": c.int("number"), "name": c.str("name")}));
    let int = |field: &str| r.get(field).and_then(Value::as_int);
    json!({
        "cycle": cycle,
        "estimate": int("estimate"),
        "due_date": int("due_date").map(format_day),
        "delegate": name_of(ModelKind::User, r.id_field("delegate_agent_id")),
        "labels": labels,
        "project": name_of(ModelKind::Project, r.id_field("project_id")),
        "milestone": name_of(ModelKind::Milestone, milestone),
        "assignee": name_of(ModelKind::User, r.id_field("assignee_id")),
        "parent": r.id_field("parent_id").and_then(|p| v.get(ModelKind::Issue, p)).map(|p| identifier(v, p)),
        "id": r.id,
        "identifier": identifier(v, r),
        "team_id": r.id_field("team_id"),
        "title": r.str("title"),
        "description": desc,
        "state": state.map(|s| json!({"id": s.id, "name": s.str("name"), "kind": s.int("kind")})),
        "priority": r.int("priority"),
        "assignee_id": r.id_field("assignee_id"),
        "delegate_agent_id": r.id_field("delegate_agent_id"),
        "label_ids": r.ids("label_ids"),
        "project_id": r.id_field("project_id"),
        "cycle_id": r.id_field("cycle_id"),
        "archived": !matches!(r.get("archived_at"), Some(Value::Null) | None),
        "created_at": r.int("created_at"),
    })
}
