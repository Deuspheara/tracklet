//! Project issues tab: filter bar, while filtering, over the shared issue list or board.
//! Owns: `render_project_issues`.
//! Depends on: `filters` (filter bar) and `list` views.
use super::*;

impl Tracklet {
    /// Issues tab: the filter bar, if it has anything to show, above the shared issue list.
    pub(super) fn render_project_issues(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let filter_bar = self.render_filter_bar(cx);
        let issues = self.render_issues(cx);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(filter_bar)
            .child(issues)
            .into_any_element()
    }
}
