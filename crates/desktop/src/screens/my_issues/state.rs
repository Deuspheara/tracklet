//! My issues state: the selected tab and its helpers.
//! Owns: `MyTab`, `MyIssuesUi`.
//! Not allowed: rendering.
use crate::i18n;
use gpui::ScrollHandle;
use std::rc::Rc;
use uuid::Uuid;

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

/// One line of the Activity timeline: when, on which issue, and the row it tells of.
pub(super) struct Event {
    pub at: i64,
    pub issue: Uuid,
    pub source: Source,
}

#[derive(Clone, Copy)]
pub(super) enum Source {
    History(Uuid),
    Comment(Uuid),
}

/// The timeline last built and the data it was built from: walking the whole history on each
/// redraw is too slow.
pub(super) struct Timeline {
    pub data: u64,
    pub me: Uuid,
    pub events: Rc<Vec<Event>>,
}

/// My issues screen state.
#[derive(Default)]
pub struct MyIssuesUi {
    pub tab: MyTab,
    /// Scroll position of the Activity timeline.
    pub(crate) activity_scroll: ScrollHandle,
    pub(super) timeline: Option<Timeline>,
}
