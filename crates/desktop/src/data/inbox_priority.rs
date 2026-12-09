//! The inbox's tabs. What the Priority tab holds is `rules::PriorityRule`.
//! Owns: `InboxTab`.
//! Not allowed: rendering or mutation.
pub use rules::PriorityRule;

/// The tab of the inbox: everything, what needs attention, or the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum InboxTab {
    #[default]
    All,
    Priority,
    Other,
}

impl InboxTab {
    pub const ALL: [InboxTab; 3] = [InboxTab::All, InboxTab::Priority, InboxTab::Other];
    pub fn label(self) -> &'static str {
        match self {
            InboxTab::All => "All",
            InboxTab::Priority => "Priority",
            InboxTab::Other => "Other",
        }
    }
}
