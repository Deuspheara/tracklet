//! Shortcut rows generated from the real keymap (`keymap.default.json` plus the user override), so they cannot drift.
//! Owns: `shortcuts_from`, `live_shortcuts`, `keycaps_of`, `matches` and the label tables.
//! Pure functions, covered by `tests.rs`.
use super::*;
use crate::i18n;

/// Embedded default keymap.
pub(super) const DEFAULT_KEYMAP: &str = include_str!("../../../keymap.default.json");

/// Action name -> (group, label). Anything not listed is shown under `Other` with a generated
/// label, so a new binding appears in the sheet without touching this table.
fn describe(action: &str) -> Option<(&'static str, i18n::Msg)> {
    let a = action.rsplit("::").next().unwrap_or(action);
    Some(match a {
        "OpenPalette" => ("General", i18n::MAC_HELP_ACTION_OPEN_PALETTE),
        "OpenSearch" => ("General", i18n::MAC_HELP_ACTION_OPEN_SEARCH),
        "OpenHelp" | "OpenShortcuts" => ("General", i18n::MAC_HELP_ACTION_OPEN_HELP),
        "GoSettings" => ("General", i18n::MAC_HELP_ACTION_GO_SETTINGS),
        "Undo" => ("General", i18n::MAC_HELP_ACTION_UNDO),
        "Redo" => ("General", i18n::MAC_HELP_ACTION_REDO),
        "CopySelection" => ("General", i18n::MAC_HELP_ACTION_COPY_SELECTION),
        "ToggleTheme" => ("General", i18n::MAC_HELP_ACTION_TOGGLE_THEME),
        "ToggleDebug" => ("General", i18n::MAC_HELP_ACTION_TOGGLE_DEBUG),
        "ClearSelection" => ("General", i18n::MAC_HELP_ACTION_CLEAR_SELECTION),
        "CloseDetail" => ("General", i18n::MAC_HELP_ACTION_CLOSE_DETAIL),
        "GoInbox" => ("Navigation", i18n::MAC_HELP_ACTION_GO_INBOX),
        "GoMyIssues" => ("Navigation", i18n::MAC_HELP_ACTION_GO_MY_ISSUES),
        "GoTeam" => ("Navigation", i18n::MAC_HELP_ACTION_GO_TEAM),
        "GoBoard" => ("Navigation", i18n::MAC_HELP_ACTION_GO_BOARD),
        "GoProjects" => ("Navigation", i18n::MAC_HELP_ACTION_GO_PROJECTS),
        "GoInitiatives" => ("Navigation", i18n::MAC_HELP_ACTION_GO_INITIATIVES),
        "GoCycles" => ("Navigation", i18n::MAC_HELP_ACTION_GO_CYCLES),
        "GoViews" => ("Navigation", i18n::MAC_HELP_ACTION_GO_VIEWS),
        "GoArchive" => ("Navigation", i18n::MAC_HELP_ACTION_GO_ARCHIVE),
        "GoTriage" => ("Navigation", i18n::MAC_HELP_ACTION_GO_TRIAGE),
        "TriageAccept" => ("Triage", i18n::MAC_HELP_ACTION_TRIAGE_ACCEPT),
        "TriageDecline" => ("Triage", i18n::MAC_HELP_ACTION_TRIAGE_DECLINE),
        "TriageDuplicate" => ("Triage", i18n::MAC_HELP_ACTION_TRIAGE_DUPLICATE),
        "TriageSnooze" => ("Triage", i18n::MAC_HELP_ACTION_TRIAGE_SNOOZE),
        "StartAgent" => ("Issues", i18n::MAC_HELP_ACTION_START_AGENT),
        "ChooseAgent" => ("Issues", i18n::MAC_HELP_ACTION_CHOOSE_AGENT),
        "PickProjectPriority" => ("Projects", i18n::MAC_HELP_ACTION_PICK_PROJECT_PRIORITY),
        "OpenProjectSwitcher" => ("Navigation", i18n::MAC_HELP_ACTION_OPEN_PROJECT_SWITCHER),
        "OpenCycleSwitcher" => ("Navigation", i18n::MAC_HELP_ACTION_OPEN_CYCLE_SWITCHER),
        "OpenViewSwitcher" => ("Navigation", i18n::MAC_HELP_ACTION_OPEN_VIEW_SWITCHER),
        "OpenInitiativeSwitcher" => ("Navigation", i18n::MAC_HELP_ACTION_OPEN_INITIATIVE_SWITCHER),
        "PrevSibling" => ("Navigation", i18n::MAC_HELP_ACTION_PREV_SIBLING),
        "NextSibling" => ("Navigation", i18n::MAC_HELP_ACTION_NEXT_SIBLING),
        "GoBack" => ("Navigation", i18n::MAC_HELP_ACTION_GO_BACK),
        "NewTab" => ("Navigation", i18n::MAC_HELP_ACTION_NEW_TAB),
        "CloseTab" => ("Navigation", i18n::MAC_HELP_ACTION_CLOSE_TAB),
        "NextTab" => ("Navigation", i18n::MAC_HELP_ACTION_NEXT_TAB),
        "PreviousTab" => ("Navigation", i18n::MAC_HELP_ACTION_PREVIOUS_TAB),
        "GoForward" => ("Navigation", i18n::MAC_HELP_ACTION_GO_FORWARD),
        "ToggleSidebar" => ("General", i18n::MAC_HELP_ACTION_TOGGLE_SIDEBAR),
        "ToggleListBoard" => ("Views", i18n::MAC_HELP_ACTION_TOGGLE_LIST_BOARD),
        "CopyLink" => ("General", i18n::MAC_HELP_ACTION_COPY_LINK),
        "CopyGitBranch" => ("Issues", i18n::MAC_HELP_ACTION_COPY_GIT_BRANCH),
        "OpenWorkspaceSwitcher" => ("General", i18n::MAC_HELP_ACTION_OPEN_WORKSPACE_SWITCHER),
        "SelectNext" => ("Navigation", i18n::MAC_HELP_ACTION_SELECT_NEXT),
        "SelectPrev" => ("Navigation", i18n::MAC_HELP_ACTION_SELECT_PREV),
        "OpenIssue" => ("Navigation", i18n::MAC_HELP_ACTION_OPEN_ISSUE),
        "ColumnLeft" => ("Navigation", i18n::MAC_HELP_ACTION_COLUMN_LEFT),
        "ColumnRight" => ("Navigation", i18n::MAC_HELP_ACTION_COLUMN_RIGHT),
        "CreateIssue" => ("Issues", i18n::MAC_HELP_ACTION_CREATE_ISSUE),
        "CreateFromTemplate" => ("Issues", i18n::MAC_HELP_ACTION_CREATE_FROM_TEMPLATE),
        "PickTemplate" => ("Issues", i18n::MAC_HELP_ACTION_PICK_TEMPLATE),
        "AddReaction" => ("Issues", i18n::MAC_HELP_ACTION_ADD_REACTION),
        "ToggleChip" => ("Issues", i18n::MAC_HELP_ACTION_TOGGLE_CHIP),
        "Toggle" => ("Views", i18n::MAC_HELP_ACTION_TOGGLE),
        "PickStatus" => ("Issues", i18n::MAC_HELP_ACTION_PICK_STATUS),
        "PickPriority" => ("Issues", i18n::MAC_HELP_ACTION_PICK_PRIORITY),
        "PickAssignee" => ("Issues", i18n::MAC_HELP_ACTION_PICK_ASSIGNEE),
        "PickLabel" => ("Issues", i18n::MAC_HELP_ACTION_PICK_LABEL),
        "ArchiveSelected" => ("Issues", i18n::MAC_HELP_ACTION_ARCHIVE_SELECTED),
        "ToggleSelect" => ("Issues", i18n::MAC_HELP_ACTION_TOGGLE_SELECT),
        "SelectAllIssues" => ("Issues", i18n::MAC_HELP_ACTION_SELECT_ALL_ISSUES),
        "ExtendSelectionUp" => ("Issues", i18n::MAC_HELP_ACTION_EXTEND_SELECTION_UP),
        "ExtendSelectionDown" => ("Issues", i18n::MAC_HELP_ACTION_EXTEND_SELECTION_DOWN),
        "CollapseGroup" => ("Navigation", i18n::MAC_HELP_ACTION_COLLAPSE_GROUP),
        "ExpandGroup" => ("Navigation", i18n::MAC_HELP_ACTION_EXPAND_GROUP),
        "MoveCardUp" => ("Issues", i18n::MAC_HELP_ACTION_MOVE_CARD_UP),
        "MoveCardDown" => ("Issues", i18n::MAC_HELP_ACTION_MOVE_CARD_DOWN),
        "MoveCardLeft" => ("Issues", i18n::MAC_HELP_ACTION_MOVE_CARD_LEFT),
        "MoveCardRight" => ("Issues", i18n::MAC_HELP_ACTION_MOVE_CARD_RIGHT),
        "OpenFilter" => ("Views", i18n::MAC_HELP_ACTION_OPEN_FILTER),
        "OpenDisplay" => ("Views", i18n::MAC_HELP_ACTION_OPEN_DISPLAY),
        "TogglePeek" => ("Views", i18n::MAC_HELP_ACTION_TOGGLE_PEEK),
        "ClearFilters" => ("Views", i18n::MAC_HELP_ACTION_CLEAR_FILTERS),
        "MyTab1" => ("Views", i18n::MAC_HELP_ACTION_MY_TAB1),
        "MyTab2" => ("Views", i18n::MAC_HELP_ACTION_MY_TAB2),
        "MyTab3" => ("Views", i18n::MAC_HELP_ACTION_MY_TAB3),
        "MyTab4" => ("Views", i18n::MAC_HELP_ACTION_MY_TAB4),
        "InboxToggleUnread" => ("Inbox", i18n::MAC_HELP_ACTION_INBOX_TOGGLE_UNREAD),
        "InboxSnooze" => ("Inbox", i18n::MAC_HELP_ACTION_INBOX_SNOOZE),
        "InboxDelete" => ("Inbox", i18n::MAC_HELP_ACTION_INBOX_DELETE),
        "ToggleInsights" => ("Views", i18n::MAC_HELP_ACTION_TOGGLE_INSIGHTS),
        "CloseInsights" => ("Insights", i18n::MAC_HELP_ACTION_CLOSE_INSIGHTS),
        "ChooseMeasure" => ("Insights", i18n::MAC_HELP_ACTION_CHOOSE_MEASURE),
        "ChooseSlice" => ("Insights", i18n::MAC_HELP_ACTION_CHOOSE_SLICE),
        "ChooseSegment" => ("Insights", i18n::MAC_HELP_ACTION_CHOOSE_SEGMENT),
        "SwitchTab" => ("Insights", i18n::MAC_HELP_ACTION_SWITCH_TAB),
        "RowUp" => ("Insights", i18n::MAC_HELP_ACTION_ROW_UP),
        "RowDown" => ("Insights", i18n::MAC_HELP_ACTION_ROW_DOWN),
        "FirstRow" => ("Insights", i18n::MAC_HELP_ACTION_FIRST_ROW),
        "LastRow" => ("Insights", i18n::MAC_HELP_ACTION_LAST_ROW),
        "ExpandRow" => ("Insights", i18n::MAC_HELP_ACTION_EXPAND_ROW),
        "CollapseRow" => ("Insights", i18n::MAC_HELP_ACTION_COLLAPSE_ROW),
        "ActivateRow" => ("Insights", i18n::MAC_HELP_ACTION_ACTIVATE_ROW),
        "PaletteNext" => ("Command menu", i18n::MAC_HELP_ACTION_PALETTE_NEXT),
        "PalettePrev" => ("Command menu", i18n::MAC_HELP_ACTION_PALETTE_PREV),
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
            Some((g, l)) => (g, i18n::t(l).to_string()),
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
