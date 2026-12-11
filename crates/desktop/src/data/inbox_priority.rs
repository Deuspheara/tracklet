//! The inbox's tabs. What the Priority tab holds is `rules::PriorityRule`.
//! Owns: `InboxTab`.
//! Not allowed: rendering or mutation.
use crate::i18n;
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
            InboxTab::All => i18n::t(i18n::MAC_LISTS_ALL),
            InboxTab::Priority => i18n::t(i18n::MAC_LISTS_PRIORITY_TAB),
            InboxTab::Other => i18n::t(i18n::MAC_LISTS_OTHER),
        }
    }
}
