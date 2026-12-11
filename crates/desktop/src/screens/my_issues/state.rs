//! My issues state: the selected tab and its helpers.
//! Owns: `MyTab`, `MyIssuesUi`.
//! Not allowed: rendering.
use crate::i18n;

/// My issues tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MyTab {
    #[default]
    Assigned,
    Created,
    Subscribed,
    Activity,
}

impl MyTab {
    /// Every tab, in display order.
    pub const ALL: [MyTab; 4] = [
        MyTab::Assigned,
        MyTab::Created,
        MyTab::Subscribed,
        MyTab::Activity,
    ];
    /// Display label.
    pub fn label(self) -> &'static str {
        match self {
            MyTab::Assigned => i18n::t(i18n::MAC_LISTS_ASSIGNED),
            MyTab::Created => i18n::t(i18n::MAC_LISTS_CREATED),
            MyTab::Subscribed => i18n::t(i18n::MAC_LISTS_SUBSCRIBED),
            MyTab::Activity => i18n::t(i18n::MAC_LISTS_ACTIVITY),
        }
    }
    /// Created and Subscribed show no status groups.
    pub fn flat(self) -> bool {
        matches!(self, MyTab::Created | MyTab::Subscribed)
    }
}

/// My issues screen state.
#[derive(Default)]
pub struct MyIssuesUi {
    pub tab: MyTab,
}
