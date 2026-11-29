//! Shortcut rows generated from the real keymap (`keymap.default.json` plus the user override), so they cannot drift.
//! Owns: `shortcuts_from`, `live_shortcuts`, `keycaps_of`, `matches` and the label tables.
//! Pure functions, covered by `tests.rs`.
use super::*;

/// Embedded default keymap.
pub(super) const DEFAULT_KEYMAP: &str = include_str!("../../../keymap.default.json");

/// Action name -> (group, label). Anything not listed is shown under `Other` with a generated
/// label, so a new binding appears in the sheet without touching this table.
fn describe(action: &str) -> Option<(&'static str, &'static str)> {
    let a = action.rsplit("::").next().unwrap_or(action);
    Some(match a {
        "OpenPalette" => ("General", "Open command menu"),
        "OpenSearch" => ("General", "Open search"),
        "OpenHelp" | "OpenShortcuts" => ("General", "Keyboard shortcuts"),
        "GoSettings" => ("General", "Open settings"),
        "Undo" => ("General", "Undo"),
        "Redo" => ("General", "Redo"),
        "CopySelection" => ("General", "Copy selected text"),
        "ToggleTheme" => ("General", "Toggle light / dark theme"),
        "ToggleDebug" => ("General", "Toggle debug panel"),
        "ClearSelection" => ("General", "Back / clear selection"),
        "CloseDetail" => ("General", "Close issue"),
        "GoInbox" => ("Navigation", "Go to inbox"),
        "GoMyIssues" => ("Navigation", "Go to my issues"),
        "GoTeam" => ("Navigation", "Go to team issues"),
        "GoBoard" => ("Navigation", "Go to board"),
        "GoProjects" => ("Navigation", "Go to projects"),
        "GoInitiatives" => ("Navigation", "Go to initiatives"),
        "GoCycles" => ("Navigation", "Go to cycles"),
        "GoViews" => ("Navigation", "Go to views"),
        "GoArchive" => ("Navigation", "Go to the team's archive"),
        "GoTriage" => ("Navigation", "Go to the team's triage"),
        "TriageAccept" => ("Triage", "Accept"),
        "TriageDecline" => ("Triage", "Decline"),
        "TriageDuplicate" => ("Triage", "Mark as duplicate"),
        "TriageSnooze" => ("Triage", "Snooze"),
        "StartAgent" => ("Issues", "Start a coding agent"),
        "ChooseAgent" => ("Issues", "Choose a coding agent"),
        "PickProjectPriority" => ("Projects", "Set the project's priority"),
        "OpenProjectSwitcher" => ("Navigation", "Open project…"),
        "OpenCycleSwitcher" => ("Navigation", "Open cycle…"),
        "OpenViewSwitcher" => ("Navigation", "Open view…"),
        "OpenInitiativeSwitcher" => ("Navigation", "Open initiative…"),
        "PrevSibling" => ("Navigation", "Previous project, cycle, team or issue"),
        "NextSibling" => ("Navigation", "Next project, cycle, team or issue"),
        "GoBack" => ("Navigation", "Go back"),
        "NewTab" => ("Navigation", "New tab"),
        "CloseTab" => ("Navigation", "Close tab"),
        "NextTab" => ("Navigation", "Next tab"),
        "PreviousTab" => ("Navigation", "Previous tab"),
        "GoForward" => ("Navigation", "Go forward"),
        "ToggleSidebar" => ("General", "Collapse / expand sidebar"),
        "ToggleListBoard" => ("Views", "Switch between list and board"),
        "CopyLink" => ("General", "Copy link"),
        "CopyGitBranch" => ("Issues", "Copy git branch name"),
        "OpenWorkspaceSwitcher" => ("General", "Switch workspace"),
        "SelectNext" => ("Navigation", "Next item"),
        "SelectPrev" => ("Navigation", "Previous item"),
        "OpenIssue" => ("Navigation", "Open issue"),
        "ColumnLeft" => ("Navigation", "Board: previous column"),
        "ColumnRight" => ("Navigation", "Board: next column"),
        "CreateIssue" => ("Issues", "Create issue"),
        "CreateFromTemplate" => ("Issues", "Create issue from template"),
        "PickTemplate" => ("Issues", "New issue: choose a template"),
        "AddReaction" => ("Issues", "Add reaction"),
        "ToggleChip" => ("Issues", "Toggle the focused reaction"),
        "Toggle" => ("Views", "Fold or unfold the focused section"),
        "PickStatus" => ("Issues", "Set status"),
        "PickPriority" => ("Issues", "Set priority"),
        "PickAssignee" => ("Issues", "Assign to"),
        "PickLabel" => ("Issues", "Add labels"),
        "ArchiveSelected" => ("Issues", "Archive"),
        "ToggleSelect" => ("Issues", "Select issue"),
        "SelectAllIssues" => ("Issues", "Select all"),
        "ExtendSelectionUp" => ("Issues", "Extend selection up"),
        "ExtendSelectionDown" => ("Issues", "Extend selection down"),
        "CollapseGroup" => ("Navigation", "Collapse group"),
        "ExpandGroup" => ("Navigation", "Expand group"),
        "MoveCardUp" => ("Issues", "Board: move card up"),
        "MoveCardDown" => ("Issues", "Board: move card down"),
        "MoveCardLeft" => ("Issues", "Board: move card left"),
        "MoveCardRight" => ("Issues", "Board: move card right"),
        "OpenFilter" => ("Views", "Filter"),
        "OpenDisplay" => ("Views", "Display options"),
        "TogglePeek" => ("Views", "Peek preview"),
        "ClearFilters" => ("Views", "Clear filters"),
        "MyTab1" => ("Views", "My issues: Assigned"),
        "MyTab2" => ("Views", "My issues: Created"),
        "MyTab3" => ("Views", "My issues: Subscribed"),
        "MyTab4" => ("Views", "My issues: Activity"),
        "InboxToggleUnread" => ("Inbox", "Mark read / unread"),
        "InboxSnooze" => ("Inbox", "Snooze"),
        "InboxDelete" => ("Inbox", "Delete notification"),
        "ToggleInsights" => ("Views", "Show / hide insights"),
        "CloseInsights" => ("Insights", "Close insights"),
        "ChooseMeasure" => ("Insights", "Choose measure"),
        "ChooseSlice" => ("Insights", "Choose slice"),
        "ChooseSegment" => ("Insights", "Choose segment"),
        "SwitchTab" => ("Insights", "Breakdown / over time"),
        "RowUp" => ("Insights", "Previous row"),
        "RowDown" => ("Insights", "Next row"),
        "FirstRow" => ("Insights", "First row"),
        "LastRow" => ("Insights", "Last row"),
        "ExpandRow" => ("Insights", "Show segments"),
        "CollapseRow" => ("Insights", "Hide segments"),
        "ActivateRow" => ("Insights", "Filter the view to the row"),
        "PaletteNext" => ("Command menu", "Next result"),
        "PalettePrev" => ("Command menu", "Previous result"),
        _ => return None,
    })
}

/// `GoSomethingNew` -> `Go something new`.
fn humanize(action: &str) -> String {
    let a = action.rsplit("::").next().unwrap_or(action);
    let mut out = String::new();
    for (i, c) in a.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// One keystroke (`cmd-shift-z`, `g`, `escape`) as keycap labels.
pub(crate) fn keycaps_of(stroke: &str, mac: bool) -> Vec<String> {
    let mut out = vec![];
    let mut parts: Vec<&str> = stroke.split('-').collect();
    // A trailing `-` key (`cmd--`) splits into an empty last part.
    if stroke.ends_with('-') && stroke.len() > 1 {
        parts.pop();
        parts.pop();
        parts.push("-");
    }
    for p in parts {
        let cap = match p {
            "cmd" | "super" | "platform" => (if mac { "⌘" } else { "Ctrl" }).to_string(),
            "ctrl" | "control" => "Ctrl".into(),
            "shift" => (if mac { "⇧" } else { "Shift" }).to_string(),
            "alt" | "option" => (if mac { "⌥" } else { "Alt" }).to_string(),
            "escape" | "esc" => "Esc".into(),
            "enter" => "Enter".into(),
            "space" => "Space".into(),
            "tab" => "Tab".into(),
            "backspace" => "⌫".into(),
            "delete" => "Del".into(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            "left" => "←".into(),
            "right" => "→".into(),
            k if k.chars().count() == 1 => k.to_uppercase(),
            k => k.to_string(),
        };
        out.push(cap);
    }
    out
}

/// Split a stroke sequence into keycap chords.
pub(super) fn chord_of(keys: &str, mac: bool) -> Vec<Vec<String>> {
    keys.split_whitespace()
        .map(|s| keycaps_of(s, mac))
        .collect()
}

/// Build the sheet content from keymap JSON sources (defaults first, user override after: for an
/// action the user rebinds, only the user's keys are shown).
pub(crate) fn shortcuts_from(sources: &[&str], mac: bool) -> Vec<Shortcut> {
    use std::collections::BTreeMap;
    // action -> (first-seen order, bindings by source index)
    let mut order: Vec<String> = vec![];
    let mut by_action: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    for (si, src) in sources.iter().enumerate() {
        let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(src) else {
            continue;
        };
        for e in entries {
            let Some(map) = e["bindings"].as_object() else {
                continue;
            };
            for (keys, action) in map {
                let Some(name) = action.as_str() else {
                    continue;
                };
                if !order.iter().any(|o| o == name) {
                    order.push(name.to_string());
                }
                by_action
                    .entry(name.to_string())
                    .or_default()
                    .push((si, keys.clone()));
            }
        }
    }
    let mut merged: Vec<Shortcut> = vec![];
    for name in order {
        let binds = &by_action[&name];
        let newest = binds.iter().map(|b| b.0).max().unwrap_or(0);
        let mut keys: Vec<String> = binds
            .iter()
            .filter(|b| b.0 == newest)
            .map(|b| b.1.clone())
            .collect();
        // Platform pairs (`cmd-z` / `ctrl-z`): show only this platform's.
        let drop_mod = if mac { "ctrl-" } else { "cmd-" };
        let keep_mod = if mac { "cmd-" } else { "ctrl-" };
        let all = keys.clone();
        keys.retain(|k| {
            !(k.contains(drop_mod) && all.iter().any(|o| *o == k.replace(drop_mod, keep_mod)))
        });
        // `?` and `shift-/` are the same key.
        keys.retain(|k| k != "shift-/" || !all.iter().any(|o| o == "?"));
        keys.truncate(2);
        let (group, label) = match describe(&name) {
            Some((g, l)) => (g, l.to_string()),
            None => ("Other", humanize(&name)),
        };
        let chords: Vec<Vec<Vec<String>>> = keys.iter().map(|k| chord_of(k, mac)).collect();
        // Same label from several actions/contexts (e.g. escape): merge alternatives.
        if let Some(prev) = merged
            .iter_mut()
            .find(|s| s.group == group && s.label == label)
        {
            for c in chords {
                if !prev.keys.contains(&c) && prev.keys.len() < 2 {
                    prev.keys.push(c);
                }
            }
        } else {
            merged.push(Shortcut {
                group,
                label,
                keys: chords,
            });
        }
    }
    merged
}

/// Shortcut rows for the default keymap plus the user override.
pub(crate) fn live_shortcuts() -> Vec<Shortcut> {
    let user = crate::keymap::user_keymap_path()
        .and_then(|p| crate::platform::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let mut src = vec![DEFAULT_KEYMAP];
    if !crate::frames::manual() && !user.is_empty() {
        src.push(&user);
    }
    shortcuts_from(&src, crate::platform::is_mac())
}

/// Case-insensitive substring match on the label or any keycap text.
pub(crate) fn matches(s: &Shortcut, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    s.label.to_lowercase().contains(&q)
        || s.keys
            .iter()
            .any(|c| c.iter().flatten().any(|k| k.to_lowercase() == q))
}
