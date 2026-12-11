//! My issues: tabs Assigned / Created / Subscribed / Activity over the shared issue list.
//! Owns: `render_my_issues`, empty state and the tab gpui actions.
//! Entry points: `Tracklet::render_my_issues`.
//! Depends on: `state::MyTab`, `tabs`, `activity`, shared list in `view::list`.
mod activity;
mod state;
mod tabs;

use super::*;
use crate::i18n;
use gpui::actions;
pub use state::{MyIssuesUi, MyTab};

actions!(tracklet, [MyTab1, MyTab2, MyTab3, MyTab4]);

impl Tracklet {
    /// My issues screen for the current tab.
    pub(crate) fn render_my_issues(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.my_ui.tab;
        let tabs = ui::tab_row(cx)
            .children(MyTab::ALL.map(|m| self.render_my_tab_pill(m, cx)))
            .into_any_element();
        let top = self.render_view_bar(Some(tabs), vec![], cx);
        // The Activity tab is a timeline: nothing to filter or lay out.
        let filter_bar = (tab != MyTab::Activity)
            .then(|| self.render_filter_bar(cx))
            .flatten();
        let body = if tab == MyTab::Activity {
            self.render_my_activity(cx)
        } else if self.items.is_empty() && !self.filter.is_empty() {
            // Filters hide everything: say so and offer to clear them.
            self.render_list_empty(cx)
        } else if self.items.is_empty() {
            self.render_my_empty(tab, cx)
        } else if self.showing_board() {
            self.render_issues(cx)
        } else {
            // Ref: 4.4 px above the first row, right padding 8 px wider than the team list.
            div()
                .flex_1()
                .min_h_0()
                .pt(px(3.4))
                .pr(px(8.))
                .flex()
                .flex_col()
                .child(self.render_team_list(cx))
                .into_any_element()
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top)
            .children(filter_bar)
            .child(body)
            .into_any_element()
    }

    fn render_my_empty(&mut self, tab: MyTab, cx: &mut Context<Self>) -> AnyElement {
        let (title, body) = match tab {
            MyTab::Assigned => (
                i18n::t(i18n::MAC_LISTS_NOTHING_ASSIGNED_TO_YOU),
                i18n::t(i18n::MAC_LISTS_ASSIGNED_HINT),
            ),
            MyTab::Created => (
                i18n::t(i18n::MAC_LISTS_YOU_HAVE_NOT_CREATED_ANY_ISSUES),
                i18n::t(i18n::MAC_LISTS_CREATED_HINT),
            ),
            _ => (
                i18n::t(i18n::MAC_LISTS_NO_SUBSCRIPTIONS_YET),
                i18n::t(i18n::MAC_LISTS_FOLLOWED_HINT),
            ),
        };
        let art = if tab == MyTab::Assigned {
            empty_states::Art::Target
        } else {
            empty_states::Art::Issues
        };
        let create =
            empty_states::secondary("my-create", i18n::t(i18n::MAC_LISTS_CREATE_ISSUE), cx)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_create(None, window, cx)
                }))
                .into_any_element();
        empty_states::empty_block(art, title, Some(body.into()), vec![create], false, cx)
    }
}
