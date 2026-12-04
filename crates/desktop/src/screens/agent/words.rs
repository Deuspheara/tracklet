//! How a step the agent takes is said, while it happens and after: the web app's words
//! (`apps/web/src/features/agent/tool-words.ts`).
//!
//! Owns: `calling`, `step`, `icon_of`, `list_groups`.
//! Not allowed: gpui, state access.
use crate::services::api_chats::Step;

/// While it is done, then once it is.
const WORDS: [(&str, &str, &str); 20] = [
    ("search_issues", "Searching issues", "Searched issues"),
    ("get_issue", "Reading an issue", "Read an issue"),
    ("list_teams", "Looking at teams", "Looked at teams"),
    ("list_labels", "Looking at labels", "Looked at labels"),
    ("list_members", "Looking at members", "Looked at members"),
    ("list_projects", "Looking at projects", "Looked at projects"),
    (
        "list_project_updates",
        "Reading project updates",
        "Read project updates",
    ),
    ("list_cycles", "Looking at cycles", "Looked at cycles"),
    (
        "list_initiatives",
        "Looking at initiatives",
        "Looked at initiatives",
    ),
    (
        "list_initiative_updates",
        "Reading initiative updates",
        "Read initiative updates",
    ),
    ("list_views", "Looking at views", "Looked at views"),
    (
        "list_dashboards",
        "Looking at dashboards",
        "Looked at dashboards",
    ),
    (
        "list_documents",
        "Looking at documents",
        "Looked at documents",
    ),
    ("get_document", "Reading a document", "Read a document"),
    (
        "get_pull_request",
        "Reading a pull request",
        "Read a pull request",
    ),
    (
        "link_pr_to_issue",
        "Linking a pull request",
        "Linked a pull request",
    ),
    ("create_issue", "Creating an issue", "Created an issue"),
    ("update_issue", "Changing an issue", "Changed an issue"),
    ("move_state", "Moving an issue", "Moved an issue"),
    ("comment", "Commenting", "Commented"),
];

/// A tool without words of its own is named by its name.
fn plain(name: &str) -> String {
    crate::screens::shared::agent_words::sentence(&name.replace('_', " "))
}

fn known(name: &str) -> Option<(&'static str, &'static str)> {
    WORDS
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|(_, doing, done)| (*doing, *done))
}

/// While a tool is being used, or asked for.
pub fn calling(name: &str) -> String {
    known(name).map_or_else(|| plain(name), |(doing, _)| doing.into())
}

/// The one line a step is listed with.
pub fn step(step: &Step) -> String {
    let not_done = match step.status.as_str() {
        "waiting" => Some("waiting for your approval"),
        "rejected" => Some("you declined this"),
        "expired" => Some("nobody approved this in time"),
        "refused" => Some("refused"),
        "failed" => Some("did not work"),
        "undone" => Some("undone"),
        _ => None,
    };
    if let Some(why) = not_done {
        return format!("{}: {why}", plain(&step.name));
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
        line.push_str(&format!(" \u{201c}{about}\u{201d}"));
    }
    if let Some(total) = step.result["total"].as_i64() {
        line.push_str(&format!(" \u{b7} {total} found"));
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
        ..=0 => "Today",
        1..=6 => "Last 7 days",
        _ => "Earlier",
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
