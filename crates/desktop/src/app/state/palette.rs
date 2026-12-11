//! Command palette data: `PaletteCmd`, `PaletteItem`.
//! Owns: plain data types (no rendering).
use super::PickerKind;
use crate::data::View;
use crate::i18n;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub enum PaletteCmd {
    Create,
    Undo,
    Redo,
    ToggleTheme,
    ToggleDebug,
    Goto(View),
    Open(Uuid),
    Pick(PickerKind),
    ClearFilter,
    FilterMine,
    FilterUnassigned,
    FilterOverdue,
    FilterKind(i64),
    FilterPriority(i64),
    SaveView,
    /// Show or hide the insights panel.
    Insights,
    Archive,
    /// Create an issue from this template.
    FromTemplate(Uuid),
    /// Write a new issue template.
    NewTemplate,
    /// Start a document (of the project or team on screen).
    NewDocument,
    /// Copy the link that opens the composer filled in like what is on screen.
    CopyNewIssueLink,
    /// Save issues as a CSV file.
    Export(ExportScope),
    /// Open the CSV import dialog.
    Import,
    RollOverCycles,
    AssignMe,
    /// Navigation and shell commands (handled by `run_nav_cmd`).
    Nav(NavCmd),
    /// Initiative commands (handled by `run_initiative_cmd`).
    Initiative(InitiativeCmd),
    /// Whole-issue commands (duplicate, delete, copy, subscribe, parent).
    Issue(IssueCmd),
}

/// What a CSV export covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportScope {
    /// The current list or board.
    View,
    /// The selected issues, the open one or the one under the cursor.
    Selection,
    Team(Uuid),
}

/// Whole-issue palette commands acting on the targets (cursor, selection or open issue).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IssueCmd {
    Duplicate,
    Delete,
    Unarchive,
    Subscribe,
    AddSubIssue,
    RemoveParent,
    Copy(super::CopyField),
}

/// Initiative palette commands, on the initiative or project page showing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InitiativeCmd {
    New,
    Edit(Uuid),
    Delete(Uuid),
    Restore(Uuid),
    ChangeStatus(Uuid),
    SetOwner(Uuid),
    SetPriority(Uuid),
    SetLabels(Uuid),
    SetParent(Uuid),
    /// Add or remove the sub-initiatives of one.
    Subs(Uuid),
    /// Add or remove the projects of an initiative.
    Projects(Uuid),
    PostUpdate(Uuid),
    /// Choose the initiatives of a project.
    OfProject(Uuid),
}

/// History, sidebar, links, favourites and workspaces.
#[derive(Clone, Debug)]
pub enum NavCmd {
    Back,
    Forward,
    NewTab,
    CloseTab,
    NextTab,
    PinTab,
    ToggleSidebar,
    ToggleListBoard,
    OpenLinkFromClipboard,
    CopyLink,
    CopyGitBranch,
    ToggleFavorite,
    SwitchWorkspace(Uuid),
    NewWorkspace,
    OpenWorkspaceSwitcher,
    SignOut,
}

#[derive(Clone, Debug)]
pub struct PaletteItem {
    pub label: String,
    pub hint: String,
    pub cmd: PaletteCmd,
}

impl NavCmd {
    /// Palette group and icon of the command.
    pub fn meta(&self) -> (&'static str, &'static str) {
        match self {
            NavCmd::Back => (i18n::t(i18n::MAC_APP_NAVIGATION), "chevron-left"),
            NavCmd::Forward => (i18n::t(i18n::MAC_APP_NAVIGATION), "chevron-right"),
            NavCmd::NewTab | NavCmd::CloseTab | NavCmd::NextTab | NavCmd::PinTab => {
                (i18n::t(i18n::MAC_APP_NAVIGATION), "layers")
            }
            NavCmd::ToggleSidebar => (i18n::t(i18n::MAC_APP_GENERAL), "panel-left"),
            NavCmd::ToggleListBoard => (i18n::t(i18n::MAC_APP_VIEWS), "layout-grid"),
            NavCmd::OpenLinkFromClipboard | NavCmd::CopyLink => {
                (i18n::t(i18n::MAC_APP_LINKS), "link")
            }
            NavCmd::CopyGitBranch => (i18n::t(i18n::MAC_APP_LINKS), "git-branch"),
            NavCmd::ToggleFavorite => (i18n::t(i18n::MAC_APP_GENERAL), "star"),
            NavCmd::SwitchWorkspace(_) | NavCmd::OpenWorkspaceSwitcher => {
                (i18n::t(i18n::MAC_APP_WORKSPACE), "building-2")
            }
            NavCmd::NewWorkspace => (i18n::t(i18n::MAC_APP_WORKSPACE), "plus"),
            NavCmd::SignOut => (i18n::t(i18n::MAC_APP_WORKSPACE), "log-out"),
        }
    }
}
