//! How a step the agent takes is said, while it happens and after: the web app's words
//! (`apps/web/src/features/agent/tool-words.ts`).
//!
//! Owns: `calling`, `step`, `icon_of`, `list_groups`.
//! Not allowed: gpui, state access.
use crate::i18n;
use crate::services::api_chats::Step;

/// While it is done, then once it is.
const WORDS: [(&str, i18n::Msg, i18n::Msg); 21] = [
    (
        "search_issues",
        i18n::MAC_AGENT_SEARCH_ISSUES_DOING,
        i18n::MAC_AGENT_SEARCH_ISSUES_DONE,
    ),
    (
        "get_issue",
        i18n::MAC_AGENT_GET_ISSUE_DOING,
        i18n::MAC_AGENT_GET_ISSUE_DONE,
    ),
    (
        "list_teams",
        i18n::MAC_AGENT_LIST_TEAMS_DOING,
        i18n::MAC_AGENT_LIST_TEAMS_DONE,
    ),
    (
        "list_labels",
        i18n::MAC_AGENT_LIST_LABELS_DOING,
        i18n::MAC_AGENT_LIST_LABELS_DONE,
    ),
    (
        "list_members",
        i18n::MAC_AGENT_LIST_MEMBERS_DOING,
        i18n::MAC_AGENT_LIST_MEMBERS_DONE,
    ),
    (
        "list_projects",
        i18n::MAC_AGENT_LIST_PROJECTS_DOING,
        i18n::MAC_AGENT_LIST_PROJECTS_DONE,
    ),
    (
        "list_project_updates",
        i18n::MAC_AGENT_PROJECT_UPDATES_DOING,
        i18n::MAC_AGENT_PROJECT_UPDATES_DONE,
    ),
    (
        "list_cycles",
        i18n::MAC_AGENT_LIST_CYCLES_DOING,
        i18n::MAC_AGENT_LIST_CYCLES_DONE,
    ),
    (
        "list_initiatives",
        i18n::MAC_AGENT_LIST_INITIATIVES_DOING,
        i18n::MAC_AGENT_LIST_INITIATIVES_DONE,
    ),
    (
        "list_initiative_updates",
        i18n::MAC_AGENT_INITIATIVE_UPDATES_DOING,
        i18n::MAC_AGENT_INITIATIVE_UPDATES_DONE,
    ),
    (
        "list_views",
        i18n::MAC_AGENT_LIST_VIEWS_DOING,
        i18n::MAC_AGENT_LIST_VIEWS_DONE,
    ),
    (
        "list_dashboards",
        i18n::MAC_AGENT_LIST_DASHBOARDS_DOING,
        i18n::MAC_AGENT_LIST_DASHBOARDS_DONE,
    ),
    (
        "dashboard_options",
        i18n::MAC_AGENT_DASHBOARD_OPTIONS_DOING,
        i18n::MAC_AGENT_DASHBOARD_OPTIONS_DONE,
    ),
    (
        "list_documents",
        i18n::MAC_AGENT_LIST_DOCUMENTS_DOING,
        i18n::MAC_AGENT_LIST_DOCUMENTS_DONE,
    ),
    (
        "get_document",
        i18n::MAC_AGENT_GET_DOCUMENT_DOING,
        i18n::MAC_AGENT_GET_DOCUMENT_DONE,
    ),
    (
        "get_pull_request",
        i18n::MAC_AGENT_GET_PULL_DOING,
        i18n::MAC_AGENT_GET_PULL_DONE,
    ),
    (
        "link_pr_to_issue",
        i18n::MAC_AGENT_LINK_PULL_DOING,
        i18n::MAC_AGENT_LINK_PULL_DONE,
    ),
    (
        "create_issue",
        i18n::MAC_AGENT_CREATE_ISSUE_DOING,
        i18n::MAC_AGENT_CREATE_ISSUE_DONE,
    ),
    (
        "update_issue",
        i18n::MAC_AGENT_UPDATE_ISSUE_DOING,
        i18n::MAC_AGENT_UPDATE_ISSUE_DONE,
    ),
    (
        "move_state",
        i18n::MAC_AGENT_MOVE_ISSUE_DOING,
        i18n::MAC_AGENT_MOVE_ISSUE_DONE,
    ),
    (
        "comment",
        i18n::MAC_AGENT_COMMENT_DOING,
        i18n::MAC_AGENT_COMMENT_DONE,
    ),
];

/// A tool without words of its own is named by its name.
fn plain(name: &str) -> String {
    crate::screens::shared::agent_words::sentence(&name.replace('_', " "))
}

fn known(name: &str) -> Option<(&'static str, &'static str)> {
    WORDS
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|(_, doing, done)| (i18n::t(*doing), i18n::t(*done)))
}

/// While a tool is being used, or asked for.
pub fn calling(name: &str) -> String {
    known(name).map_or_else(|| plain(name), |(doing, _)| doing.into())
}

/// The one line a step is listed with.
pub fn step(step: &Step) -> String {
    let not_done = match step.status.as_str() {
        "waiting" => Some(i18n::t(i18n::MAC_AGENT_STEP_WAITING)),
        "rejected" => Some(i18n::t(i18n::MAC_AGENT_STEP_REJECTED)),
        "expired" => Some(i18n::t(i18n::MAC_AGENT_STEP_EXPIRED)),
        "refused" => Some(i18n::t(i18n::MAC_AGENT_STEP_REFUSED)),
        "failed" => Some(i18n::t(i18n::MAC_AGENT_STEP_FAILED)),
        "undone" => Some(i18n::t(i18n::MAC_AGENT_STEP_UNDONE)),
        _ => None,
    };
    if let Some(why) = not_done {
        return i18n::fill(
            &i18n::fill(
                i18n::t(i18n::MAC_AGENT_STEP_SAID),
                "tool",
                plain(&step.name),
            ),
            "why",
            why,
        );
    }
    if step.status != "done" {
        return calling(&step.name);
    }
    let mut line =
        known(&step.name).map_or_else(|| plain(&step.name), |(_, done)| done.to_string());
    let about = ["query", "issue", "pull_request", "title"]
        .iter()
        .find_map(|field| step.input.get(*field).filter(|v| !v.is_null()))
        .and_then(|v| v.as_str());
    if let Some(about) = about.filter(|a| !a.is_empty()) {
        line.push(' ');
        line.push_str(&i18n::fill(
            i18n::t(i18n::MAC_AGENT_STEP_ABOUT),
            "text",
            about,
        ));
    }
    if let Some(total) = step.result["total"].as_i64() {
        let found = if total == 1 {
            i18n::MAC_AGENT_ONE_FOUND
        } else {
            i18n::MAC_AGENT_MANY_FOUND
        };
        line.push_str(" \u{b7} ");
        line.push_str(&i18n::fill(i18n::t(found), "count", total));
    }
    line
}

/// The glyph of what a tool does.
pub fn icon_of(name: &str) -> &'static str {
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| name.starts_with(p));
    if name.contains("pr_to") || name.contains("pull") {
        "git-pull-request"
    } else if starts(&["search"]) {
        "search"
    } else if starts(&["list", "get", "read"]) {
        "eye"
    } else if starts(&["create", "add"]) {
        "plus"
    } else if name == "comment" || starts(&["post"]) {
        "message-circle"
    } else if starts(&["delete", "archive"]) {
        "trash-2"
    } else {
        "pencil"
    }
}

const DAY_MS: i64 = 86_400_000;

/// The heading chats last used at `used_at` stand under, seen at `now`; newest first.
pub fn age_group(used_at: i64, now: i64) -> &'static str {
    match now.div_euclid(DAY_MS) - used_at.div_euclid(DAY_MS) {
        ..=0 => i18n::t(i18n::MAC_AGENT_TODAY),
        1..=6 => i18n::t(i18n::MAC_AGENT_LAST_WEEK),
        _ => i18n::t(i18n::MAC_AGENT_EARLIER),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(name: &str, status: &str, input: serde_json::Value, result: serde_json::Value) -> Step {
        Step {
            name: name.into(),
            input,
            status: status.into(),
            call: None,
            summary: None,
            problem: None,
            result,
            can_undo: false,
            approval: None,
        }
    }

    #[test]
    fn a_step_says_what_it_does_and_how_it_went() {
        let searched = at(
            "search_issues",
            "done",
            json!({"query": "upload"}),
            json!({"total": 3}),
        );
        assert_eq!(
            step(&searched),
            "Searched issues \u{201c}upload\u{201d} \u{b7} 3 found"
        );
        let running = at("search_issues", "allowed", json!({}), json!(null));
        assert_eq!(step(&running), "Searching issues");
        let waits = at("delete_issue", "waiting", json!({}), json!(null));
        assert_eq!(step(&waits), "Delete issue: waiting for your approval");
        assert_eq!(calling("create_cycle"), "Create cycle");
        assert_eq!(calling("list_members"), "Looking at members");
        assert_eq!(icon_of("link_pr_to_issue"), "git-pull-request");
        assert_eq!(icon_of("delete_issue"), "trash-2");
    }

    #[test]
    fn chats_stand_under_when_they_were_used() {
        let now = 10 * DAY_MS + 5;
        assert_eq!(age_group(10 * DAY_MS, now), "Today");
        assert_eq!(age_group(10 * DAY_MS - 1, now), "Last 7 days");
        assert_eq!(age_group(4 * DAY_MS, now), "Last 7 days");
        assert_eq!(age_group(4 * DAY_MS - 1, now), "Earlier");
    }
}
