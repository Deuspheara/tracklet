//! My issues state: the selected tab and its helpers.
//! Owns: `MyTab`, `MyIssuesUi`.
//! Not allowed: rendering.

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
            MyTab::Assigned => "Assigned",
            MyTab::Created => "Created",
            MyTab::Subscribed => "Subscribed",
            MyTab::Activity => "Activity",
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
