//! Stable strings for views: what the per-route memory, the persisted last route and the pinned
//! tabs are keyed by.
//!
//! Owns: `route_key`, `parse_route_key`. Pure functions.
//! Not allowed: gpui, state access.
use crate::data::{SettingsPage, View};
use uuid::Uuid;

/// Stable string for a view (memory map key, persisted last route).
pub fn route_key(v: &View) -> String {
    match v {
        View::MyIssues => "my".into(),
        View::Inbox => "inbox".into(),
        View::Team(t) => format!("team:{t}"),
        View::Board(t) => format!("board:{t}"),
        View::Projects => "projects".into(),
        View::Cycles => "cycles".into(),
        View::Views => "views".into(),
        View::TeamProjects(t) => format!("team-projects:{t}"),
        View::TeamCycles(t) => format!("team-cycles:{t}"),
        View::TeamViews(t) => format!("team-views:{t}"),
        View::Project(p) => format!("project:{p}"),
        View::Initiatives => "initiatives".into(),
        View::Initiative(i) => format!("initiative:{i}"),
        View::Cycle(c) => format!("cycle:{c}"),
        View::Saved(s) => format!("saved:{s}"),
        View::Gallery => "gallery".into(),
        View::Settings(p) => format!("settings:{}", settings_key(*p)),
        View::Search => "search".into(),
        View::Archive(t) => format!("archive:{t}"),
        View::Triage(t) => format!("triage:{t}"),
        View::Documents(None) => "documents".into(),
        View::Documents(Some(t)) => format!("documents:{t}"),
        View::Document(d) => format!("document:{d}"),
        View::Drafts => "drafts".into(),
        View::Agent(None) => "agent".into(),
        View::Agent(Some(chat)) => format!("agent:{chat}"),
        View::Pulse => "pulse".into(),
        View::Dashboards => "dashboards".into(),
        View::Dashboard(d) => format!("dashboard:{d}"),
    }
}

fn settings_key(p: SettingsPage) -> &'static str {
    match p {
        SettingsPage::Preferences => "preferences",
        SettingsPage::Profile => "profile",
        SettingsPage::Notifications => "notifications",
        SettingsPage::Connect => "connect",
        SettingsPage::AgentActions => "agents",
        SettingsPage::Labels => "labels",
        SettingsPage::Templates => "templates",
        SettingsPage::Workspace => "workspace",
        SettingsPage::Teams => "teams",
        SettingsPage::Members => "members",
        SettingsPage::Tokens => "tokens",
        SettingsPage::Connections => "connections",
        SettingsPage::Github => "github",
        SettingsPage::Webhooks => "webhooks",
        SettingsPage::ConnectedApps => "connected-apps",
        SettingsPage::Subscription => "subscription",
    }
}

/// Inverse of [`route_key`]; `None` for unknown keys.
pub fn parse_route_key(k: &str) -> Option<View> {
    let id = |s: &str| Uuid::parse_str(s).ok();
    let (head, tail) = k.split_once(':').unwrap_or((k, ""));
    Some(match head {
        "my" => View::MyIssues,
        "inbox" => View::Inbox,
        "projects" => View::Projects,
        "cycles" => View::Cycles,
        "views" => View::Views,
        "team-projects" => View::TeamProjects(id(tail)?),
        "team-cycles" => View::TeamCycles(id(tail)?),
        "team-views" => View::TeamViews(id(tail)?),
        "gallery" => View::Gallery,
        "search" => View::Search,
        "archive" => View::Archive(id(tail)?),
        "triage" => View::Triage(id(tail)?),
        "documents" if tail.is_empty() => View::Documents(None),
        "documents" => View::Documents(Some(id(tail)?)),
        "document" => View::Document(id(tail)?),
        "drafts" => View::Drafts,
        "agent" if tail.is_empty() => View::Agent(None),
        "agent" => View::Agent(Some(id(tail)?)),
        "pulse" => View::Pulse,
        "dashboards" => View::Dashboards,
        "dashboard" => View::Dashboard(id(tail)?),
        "team" => View::Team(id(tail)?),
        "board" => View::Board(id(tail)?),
        "project" => View::Project(id(tail)?),
        "initiatives" => View::Initiatives,
        "initiative" => View::Initiative(id(tail)?),
        "cycle" => View::Cycle(id(tail)?),
        "saved" => View::Saved(id(tail)?),
        "settings" => View::Settings(match tail {
            "preferences" => SettingsPage::Preferences,
            "profile" => SettingsPage::Profile,
            "notifications" => SettingsPage::Notifications,
            "connect" => SettingsPage::Connect,
            "agents" => SettingsPage::AgentActions,
            "labels" => SettingsPage::Labels,
            "templates" => SettingsPage::Templates,
            "workspace" => SettingsPage::Workspace,
            "teams" => SettingsPage::Teams,
            "members" => SettingsPage::Members,
            "tokens" => SettingsPage::Tokens,
            "connections" => SettingsPage::Connections,
            "github" => SettingsPage::Github,
            "webhooks" => SettingsPage::Webhooks,
            "connected-apps" => SettingsPage::ConnectedApps,
            "subscription" => SettingsPage::Subscription,
            _ => return None,
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_keys_round_trip() {
        let id = Uuid::from_u128(42);
        for v in [
            View::MyIssues,
            View::Inbox,
            View::Team(id),
            View::Board(id),
            View::Projects,
            View::Cycles,
            View::Views,
            View::TeamProjects(id),
            View::TeamCycles(id),
            View::TeamViews(id),
            View::Project(id),
            View::Initiatives,
            View::Initiative(id),
            View::Cycle(id),
            View::Saved(id),
            View::Settings(SettingsPage::Members),
            View::Search,
        ] {
            assert_eq!(parse_route_key(&route_key(&v)), Some(v));
        }
        assert_eq!(parse_route_key("team:nope"), None);
        assert_eq!(parse_route_key("???"), None);
    }
}
