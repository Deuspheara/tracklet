//! Palette rows: command group/icon metadata, keycap hints and the right-aligned row hint.
//!
//! Owns: `palette_meta`, `keycaps`, `Tracklet::render_row_hint`.
//! Entry points: `palette_meta`, `keycaps`.
//! Depends on: `app::PaletteCmd`.
use super::*;
use crate::i18n;

/// Group label and icon for a palette command (kept in the view: the command list stays flat).
pub(crate) fn palette_meta(cmd: &PaletteCmd) -> (&'static str, &'static str) {
    match cmd {
        PaletteCmd::Create => (i18n::t(i18n::MAC_SHELL_CREATE), "square-pen"),
        PaletteCmd::Export(_) => (i18n::t(i18n::MAC_SHELL_IMPORT_AND_EXPORT), "arrow-up"),
        PaletteCmd::Import => (i18n::t(i18n::MAC_SHELL_IMPORT_AND_EXPORT), "arrow-down"),
        PaletteCmd::Pick(PickerKind::Assignee) | PaletteCmd::AssignMe => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "circle-user-round")
        }
        PaletteCmd::Pick(PickerKind::Status) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "status-progress")
        }
        PaletteCmd::Pick(PickerKind::Priority) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "priority-medium")
        }
        PaletteCmd::Pick(PickerKind::Label) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "label-oval")
        }
        PaletteCmd::Pick(PickerKind::Project) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "folder-kanban")
        }
        PaletteCmd::Pick(PickerKind::Cycle) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "refresh-cw")
        }
        PaletteCmd::Pick(PickerKind::Milestone) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "target")
        }
        PaletteCmd::Pick(PickerKind::Delegate) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "bot"),
        PaletteCmd::Pick(PickerKind::Due) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "calendar"),
        PaletteCmd::Pick(PickerKind::Estimate) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "target")
        }
        PaletteCmd::Pick(PickerKind::Parent) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "corner-down-right")
        }
        PaletteCmd::Pick(PickerKind::Team) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "layers"),
        PaletteCmd::Pick(PickerKind::Template | PickerKind::TemplateScope)
        | PaletteCmd::FromTemplate(_)
        | PaletteCmd::NewTemplate => (i18n::t(i18n::MAC_SHELL_TEMPLATES), "file-text"),
        PaletteCmd::Pick(PickerKind::GoTo(_)) => {
            (i18n::t(i18n::MAC_SHELL_NAVIGATION), "arrow-right")
        }
        PaletteCmd::Pick(PickerKind::RelationType) => (i18n::t(i18n::MAC_SHELL_RELATIONS), "link"),
        PaletteCmd::Pick(PickerKind::Agent) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "bot"),
        PaletteCmd::Pick(PickerKind::Recurrence) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "repeat")
        }
        PaletteCmd::Pick(PickerKind::Reminder) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "clock"),
        PaletteCmd::Pick(PickerKind::Relation(k)) => (i18n::t(i18n::MAC_SHELL_RELATIONS), k.icon()),
        PaletteCmd::Issue(IssueCmd::Duplicate) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "copy"),
        PaletteCmd::Issue(IssueCmd::Delete) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "trash-2"),
        PaletteCmd::Issue(IssueCmd::Unarchive) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "archive-restore")
        }
        PaletteCmd::Issue(IssueCmd::Subscribe) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "bell"),
        PaletteCmd::Issue(IssueCmd::AddSubIssue) => {
            (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "plus")
        }
        PaletteCmd::Issue(IssueCmd::RemoveParent) => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "x"),
        PaletteCmd::Issue(IssueCmd::Copy(_)) => (i18n::t(i18n::MAC_SHELL_COPY), "link"),
        PaletteCmd::Archive => (i18n::t(i18n::MAC_SHELL_ISSUE_ACTIONS), "archive"),
        PaletteCmd::Undo | PaletteCmd::Redo => (i18n::t(i18n::MAC_SHELL_GENERAL), "repeat"),
        PaletteCmd::ToggleTheme => (i18n::t(i18n::MAC_SHELL_GENERAL), "sun"),
        PaletteCmd::Insights => (i18n::t(i18n::MAC_SHELL_VIEWS), "chart-column"),
        PaletteCmd::ToggleDebug | PaletteCmd::SaveView | PaletteCmd::RollOverCycles => {
            (i18n::t(i18n::MAC_SHELL_GENERAL), "settings")
        }
        PaletteCmd::Goto(View::Inbox) => (i18n::t(i18n::MAC_SHELL_NAVIGATION), "inbox"),
        PaletteCmd::Goto(View::Projects | View::TeamProjects(_) | View::Project(_)) => {
            (i18n::t(i18n::MAC_SHELL_NAVIGATION), "box")
        }
        PaletteCmd::Goto(View::Cycles | View::TeamCycles(_) | View::Cycle(_)) => {
            (i18n::t(i18n::MAC_SHELL_NAVIGATION), "refresh-cw")
        }
        PaletteCmd::Goto(View::Initiatives | View::Initiative(_)) => {
            (i18n::t(i18n::MAC_SHELL_NAVIGATION), "target")
        }
        PaletteCmd::Goto(View::Board(_)) => (i18n::t(i18n::MAC_SHELL_NAVIGATION), "layout-grid"),
        PaletteCmd::Goto(View::Drafts) => (i18n::t(i18n::MAC_SHELL_NAVIGATION), "square-pen"),
        PaletteCmd::Goto(View::Agent(_)) => (i18n::t(i18n::MAC_SHELL_NAVIGATION), "bot"),
        PaletteCmd::Goto(View::Pulse) => (i18n::t(i18n::MAC_SHELL_NAVIGATION), "bell"),
        PaletteCmd::Goto(View::Dashboards | View::Dashboard(_)) => {
            (i18n::t(i18n::MAC_SHELL_NAVIGATION), "chart-column")
        }
        PaletteCmd::CopyNewIssueLink => (i18n::t(i18n::MAC_SHELL_COPY), "link"),
        PaletteCmd::NewDocument | PaletteCmd::Goto(View::Documents(_) | View::Document(_)) => {
            (i18n::t(i18n::MAC_SHELL_DOCUMENTS), "file-text")
        }
        PaletteCmd::Goto(_) => (i18n::t(i18n::MAC_SHELL_NAVIGATION), "layers"),
        PaletteCmd::Open(_) => (i18n::t(i18n::MAC_SHELL_ISSUES), "hash"),
        PaletteCmd::Nav(c) => c.meta(),
        PaletteCmd::Initiative(InitiativeCmd::New) => {
            (i18n::t(i18n::MAC_SHELL_INITIATIVES), "plus")
        }
        PaletteCmd::Initiative(InitiativeCmd::Delete(_)) => {
            (i18n::t(i18n::MAC_SHELL_INITIATIVES), "trash-2")
        }
        PaletteCmd::Initiative(_) => (i18n::t(i18n::MAC_SHELL_INITIATIVES), "target"),
        PaletteCmd::ClearFilter
        | PaletteCmd::FilterMine
        | PaletteCmd::FilterUnassigned
        | PaletteCmd::FilterOverdue
        | PaletteCmd::FilterKind(_)
        | PaletteCmd::FilterPriority(_) => (i18n::t(i18n::MAC_SHELL_FILTER), "filter"),
    }
}

/// Keycap hints: "G I" and "⇧⌘Z" render as one cap per key.
pub(crate) fn keycaps(hint: &str, cx: &mut Context<Tracklet>) -> Vec<AnyElement> {
    let t = theme(cx);
    let parts: Vec<String> = if hint.contains(' ') {
        hint.split(' ').map(String::from).collect()
    } else {
        hint.chars().map(|c| c.to_string()).collect()
    };
    parts
        .into_iter()
        .map(|k| {
            shortcut_chip(k, cx)
                .h(px(19.))
                .min_w(px(19.))
                .text_size(t.text.micro)
                .into_any_element()
        })
        .collect()
}

impl Tracklet {
    /// Row hint.
    pub(crate) fn render_row_hint(
        &self,
        text: Option<String>,
        w: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        div()
            .w(px(w))
            .flex_none()
            .flex()
            .justify_end()
            .text_size(t.text.micro)
            .text_color(t.colors.text_secondary.opacity(0.8))
            .children(text)
            .into_any_element()
    }
}
