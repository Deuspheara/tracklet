//! Issue detail pane state (editors, rich replicas, pending flushes).
//! Owns: plain data types (no rendering).
use gpui::{Entity, Subscription};
use model::richtext::RichDoc;
use ui::TextInput;
use ui::input::RemoteCursor;
use uuid::Uuid;

pub struct Detail {
    pub id: Uuid,
    pub title: Entity<TextInput>,
    pub desc: Entity<TextInput>,
    pub comment: Entity<TextInput>,
    /// The local Loro replica of the description (marks, blocks, scoped undo stack).
    pub rich: RichDoc,
    /// Composer replica for the new comment (its snapshot becomes the comment body).
    pub comment_doc: RichDoc,
    /// Last description bytes merged from the pool (skips redundant imports).
    pub desc_seen: Vec<u8>,
    pub desc_pending: Vec<Vec<u8>>,
    /// The description is markdown stored as plain text: offered to be formatted.
    pub unformatted: bool,
    /// Capture/demo override for the remote carets drawn in the description.
    pub demo_cursors: Option<Vec<RemoteCursor>>,
    pub title_gen: u64,
    pub desc_gen: u64,
    pub scroll: gpui::ScrollHandle,
    /// Inline "Add sub-issue" composer (title only, Enter creates and stays open).
    pub sub_input: Entity<TextInput>,
    pub sub_composing: bool,
    /// Comment the composer replies to (becomes `parent_id`).
    pub reply_to: Option<Uuid>,
    /// Comment threads whose replies are folded.
    pub collapsed: std::collections::HashSet<Uuid>,
    /// Own comment being edited, with its editor.
    pub editing: Option<(Uuid, Entity<TextInput>)>,
    /// Text the comment editor started from (the base of the merge on save).
    pub editing_base: String,
    /// Open emoji picker (reacting to the issue or to one of its comments).
    pub reaction_picker: Option<ReactionPickerUi>,
    pub _subs: Vec<Subscription>,
}

/// `ui::trigger_bounds` key of the add button after the issue's own reactions.
pub const ISSUE_REACTION_ANCHOR: &str = "react-issue";

/// The open emoji picker and what it reacts to.
pub struct ReactionPickerUi {
    /// The issue it opened on (the open one, or the one previewed in the inbox).
    pub issue: Uuid,
    /// The comment reacted to; `None` is the issue itself.
    pub comment: Option<Uuid>,
    /// `ui::trigger_bounds` key of the button it opened from.
    pub anchor: gpui::SharedString,
    pub picker: Entity<ui::EmojiPicker>,
    /// Focus to hand back when the picker closes.
    pub prev: Option<gpui::FocusHandle>,
    pub _sub: Subscription,
}
