//! Inbox screen state: menus, undo, local snooze / archive sets and the `NRow` view model.
//! Owns: `InboxUi`, `InboxMenu`, `InboxUndo`, `NRow`, notification kind constants.
//! Not allowed: rendering.
use super::*;

/// Notification kind: assigned to you.
pub(crate) const KIND_ASSIGNED: i64 = 0;

/// Notification kind: mention.
pub(crate) const KIND_MENTION: i64 = 1;

/// Notification kind: status change.
pub(crate) const KIND_STATUS: i64 = 2;

/// Notification kind: comment.
pub(crate) const KIND_COMMENT: i64 = 3;

/// Notification kind: reminder.
pub(crate) const KIND_REMINDER: i64 = 4;

/// Notification kind: completed.
pub(crate) const KIND_COMPLETED: i64 = 5;

/// Notification kind: a followed document changed (`issue_id` holds the document).
pub(crate) const KIND_DOCUMENT: i64 = model::NOTIFICATION_DOCUMENT;

/// Notification kind: reactions on my issue or comment (grouped per target by the server).
pub(crate) const KIND_REACTION: i64 = model::NOTIFICATION_REACTION;

/// Header menu currently open.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum InboxMenu {
    Ellipsis,
    Filter,
    /// The values of one filter dimension (submenu of `Filter`).
    FilterBy(FilterDim),
    Display,
    /// What the Priority tab holds.
    Priority,
    Snooze,
}

/// What the toast's Undo restores.
#[derive(Clone, Debug)]
pub struct InboxUndo {
    pub text: String,
    pub id: Uuid,
    pub at: Instant,
}

/// Inbox screen state (selection, local snooze / archive sets, menus, scroll).
pub struct InboxUi {
    /// The notification shown in the preview pane (`None` = nothing selected, illustration).
    pub sel: Option<Uuid>,
    pub snoozed: HashMap<Uuid, i64>,
    pub archived: HashSet<Uuid>,
    pub menu: Option<InboxMenu>,
    pub show_snoozed: bool,
    pub show_read: bool,
    pub unread_first: bool,
    pub oldest_first: bool,
    pub show_id: bool,
    pub show_status: bool,
    pub filters: InboxFilters,
    pub tab: InboxTab,
    pub undo: Option<InboxUndo>,
    /// Dismissed rows still animating out.
    pub(super) leaving: Vec<LeavingNotification>,
    pub scroll: ScrollHandle,
    pub preview_scroll: ScrollHandle,
    /// Open emoji picker of the preview pane.
    pub reaction_picker: Option<crate::app::ReactionPickerUi>,
}

impl Default for InboxUi {
    fn default() -> Self {
        Self {
            sel: None,
            snoozed: HashMap::new(),
            archived: HashSet::new(),
            menu: None,
            show_snoozed: false,
            show_read: true,
            unread_first: false,
            oldest_first: false,
            show_id: true,
            show_status: true,
            filters: InboxFilters::default(),
            tab: InboxTab::All,
            undo: None,
            leaving: vec![],
            scroll: ScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            reaction_picker: None,
        }
    }
}

#[cfg(test)]
impl InboxUi {
    /// Rows still animating out.
    pub(crate) fn leaving_len(&self) -> usize {
        self.leaving.len()
    }
}

/// A dismissed notification fading out of the list.
pub(super) struct LeavingNotification {
    /// Index the row had in the list.
    pub(super) at: usize,
    /// Distinguishes two exits (animation id and expiry).
    pub(super) generation: u64,
    pub(super) row: NRow,
}

/// Notification row view model.
#[derive(Clone)]
pub(super) struct NRow {
    pub(super) id: Uuid,
    pub(super) unread: bool,
    pub(super) kind: i64,
    pub(super) actor: String,
    pub(super) actor_agent: bool,
    pub(super) title: String,
    pub(super) sub: String,
    pub(super) state: Option<(i64, Hsla)>,
    pub(super) at: i64,
}
