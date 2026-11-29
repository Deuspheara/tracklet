//! Palette rows: command group/icon metadata, keycap hints and the right-aligned row hint.
//!
//! Owns: `palette_meta`, `keycaps`, `Tracklet::render_row_hint`.
//! Entry points: `palette_meta`, `keycaps`.
//! Depends on: `app::PaletteCmd`.
use super::*;

/// Group label and icon for a palette command (kept in the view: the command list stays flat).
pub(crate) fn palette_meta(cmd: &PaletteCmd) -> (&'static str, &'static str) {
    match cmd {
        PaletteCmd::Create => ("Create", "square-pen"),
        PaletteCmd::Export(_) => ("Import and export", "arrow-up"),
        PaletteCmd::Import => ("Import and export", "arrow-down"),
        PaletteCmd::Pick(PickerKind::Assignee) | PaletteCmd::AssignMe => {
            ("Issue actions", "circle-user-round")
        }
        PaletteCmd::Pick(PickerKind::Status) => ("Issue actions", "status-progress"),
        PaletteCmd::Pick(PickerKind::Priority) => ("Issue actions", "priority-medium"),
        PaletteCmd::Pick(PickerKind::Label) => ("Issue actions", "label-oval"),
        PaletteCmd::Pick(PickerKind::Project) => ("Issue actions", "folder-kanban"),
        PaletteCmd::Pick(PickerKind::Cycle) => ("Issue actions", "refresh-cw"),
        PaletteCmd::Pick(PickerKind::Milestone) => ("Issue actions", "target"),
        PaletteCmd::Pick(PickerKind::Delegate) => ("Issue actions", "bot"),
        PaletteCmd::Pick(PickerKind::Due) => ("Issue actions", "calendar"),
        PaletteCmd::Pick(PickerKind::Estimate) => ("Issue actions", "target"),
        PaletteCmd::Pick(PickerKind::Parent) => ("Issue actions", "corner-down-right"),
        PaletteCmd::Pick(PickerKind::Team) => ("Issue actions", "layers"),
        PaletteCmd::Pick(PickerKind::Template | PickerKind::TemplateScope)
        | PaletteCmd::FromTemplate(_)
        | PaletteCmd::NewTemplate => ("Templates", "file-text"),
        PaletteCmd::Pick(PickerKind::GoTo(_)) => ("Navigation", "arrow-right"),
        PaletteCmd::Pick(PickerKind::RelationType) => ("Relations", "link"),
        PaletteCmd::Pick(PickerKind::Agent) => ("Issue actions", "bot"),
        PaletteCmd::Pick(PickerKind::Recurrence) => ("Issue actions", "repeat"),
        PaletteCmd::Pick(PickerKind::Reminder) => ("Issue actions", "clock"),
        PaletteCmd::Pick(PickerKind::Relation(k)) => ("Relations", k.icon()),
        PaletteCmd::Issue(IssueCmd::Duplicate) => ("Issue actions", "copy"),
        PaletteCmd::Issue(IssueCmd::Delete) => ("Issue actions", "trash-2"),
        PaletteCmd::Issue(IssueCmd::Unarchive) => ("Issue actions", "archive-restore"),
        PaletteCmd::Issue(IssueCmd::Subscribe) => ("Issue actions", "bell"),
        PaletteCmd::Issue(IssueCmd::AddSubIssue) => ("Issue actions", "plus"),
        PaletteCmd::Issue(IssueCmd::RemoveParent) => ("Issue actions", "x"),
        PaletteCmd::Issue(IssueCmd::Copy(_)) => ("Copy", "link"),
        PaletteCmd::Archive => ("Issue actions", "archive"),
        PaletteCmd::Undo | PaletteCmd::Redo => ("General", "repeat"),
        PaletteCmd::ToggleTheme => ("General", "sun"),
        PaletteCmd::Insights => ("Views", "chart-column"),
        PaletteCmd::ToggleDebug | PaletteCmd::SaveView | PaletteCmd::RollOverCycles => {
            ("General", "settings")
        }
        PaletteCmd::Goto(View::Inbox) => ("Navigation", "inbox"),
        PaletteCmd::Goto(View::Projects | View::TeamProjects(_) | View::Project(_)) => {
            ("Navigation", "box")
        }
        PaletteCmd::Goto(View::Cycles | View::TeamCycles(_) | View::Cycle(_)) => {
            ("Navigation", "refresh-cw")
        }
        PaletteCmd::Goto(View::Initiatives | View::Initiative(_)) => ("Navigation", "target"),
        PaletteCmd::Goto(View::Board(_)) => ("Navigation", "layout-grid"),
        PaletteCmd::Goto(View::Drafts) => ("Navigation", "square-pen"),
        PaletteCmd::Goto(View::Agent(_)) => ("Navigation", "bot"),
        PaletteCmd::Goto(View::Pulse) => ("Navigation", "bell"),
        PaletteCmd::Goto(View::Dashboards | View::Dashboard(_)) => ("Navigation", "chart-column"),
        PaletteCmd::CopyNewIssueLink => ("Copy", "link"),
        PaletteCmd::NewDocument | PaletteCmd::Goto(View::Documents(_) | View::Document(_)) => {
            ("Documents", "file-text")
        }
        PaletteCmd::Goto(_) => ("Navigation", "layers"),
        PaletteCmd::Open(_) => ("Issues", "hash"),
        PaletteCmd::Nav(c) => c.meta(),
        PaletteCmd::Initiative(InitiativeCmd::New) => ("Initiatives", "plus"),
        PaletteCmd::Initiative(InitiativeCmd::Delete(_)) => ("Initiatives", "trash-2"),
        PaletteCmd::Initiative(_) => ("Initiatives", "target"),
        PaletteCmd::ClearFilter
        | PaletteCmd::FilterMine
        | PaletteCmd::FilterUnassigned
        | PaletteCmd::FilterOverdue
        | PaletteCmd::FilterKind(_)
        | PaletteCmd::FilterPriority(_) => ("Filter", "filter"),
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
