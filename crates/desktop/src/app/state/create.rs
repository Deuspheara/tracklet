//! Create-issue modal draft state; the same modal edits an issue template.
//! Owns: plain data types (no rendering).
use gpui::{Entity, Subscription};
use ui::TextInput;
use uuid::Uuid;

pub struct CreateState {
    pub title: Entity<TextInput>,
    pub desc: Entity<TextInput>,
    /// Sub-issues to create with the issue, one title per line.
    pub sub_issues: Entity<TextInput>,
    /// The team of the draft. `Uuid::nil()` while editing a workspace template, which no team
    /// owns: team-scoped choices (status, team labels) are then empty.
    pub team: Uuid,
    pub state: Option<Uuid>,
    pub priority: i64,
    pub assignee: Option<Uuid>,
    pub parent: Option<Uuid>,
    pub project: Option<Uuid>,
    pub labels: Vec<Uuid>,
    pub due: Option<i64>,
    pub estimate: Option<i64>,
    pub create_more: bool,
    /// Files to attach once the issue exists. A saved draft keeps the text only.
    pub files: Vec<crate::attach::NewFile>,
    /// How often the issue repeats, as `(unit, every)`.
    pub repeat: Option<(i64, i64)>,
    /// The saved draft this composer is editing.
    pub draft: Option<Uuid>,
    /// Closing was asked for with unsaved text: the composer asks what to do with it.
    pub confirm_close: bool,
    /// Holds the keyboard while it asks, so that no field takes typing.
    pub ask_focus: gpui::FocusHandle,
    /// Set while the modal edits a template instead of creating an issue.
    pub template: Option<TemplateEdit>,
    /// The template last applied to the draft.
    pub applied: Option<AppliedTemplate>,
    pub _subs: Vec<Subscription>,
}

/// What makes the create modal a template editor.
pub struct TemplateEdit {
    /// The template being edited; `None` for a new one.
    pub id: Option<Uuid>,
    pub name: Entity<TextInput>,
}

/// A template applied to the draft, with the text it filled in, so that switching templates
/// replaces that text but never something the user typed.
#[derive(Clone, Debug)]
pub struct AppliedTemplate {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub sub_issues: String,
}
