//! My issues tab switching, tab pills and subscription query.
//! Owns: `set_my_tab`, `subscribed_issue_ids`, `render_my_tab_pill`.
//! Depends on: `state::MyTab`.
use super::*;

impl Tracklet {
    /// Switch tab and rebuild the issue query.
    pub(crate) fn set_my_tab(&mut self, tab: MyTab, cx: &mut Context<Self>) {
        if self.my_ui.tab != tab {
            self.my_ui.tab = tab;
            self.my_ui.activity_scroll.set_offset(Default::default());
            self.cursor = 0;
            self.rebuild_query(cx);
            cx.notify();
        }
    }

    /// Issue ids I follow by the implicit rule: created, assigned, or notified about. My own
    /// choices (`IssueSubscription`) are applied on top (`apply_subscription_overrides`).
    pub(crate) fn subscribed_issue_ids(&self) -> std::collections::HashSet<Uuid> {
        let me = self.me;
        self.sync
            .read(|c| crate::data::implicit_subscriptions(&c.pool, me))
    }

    /// One tab pill (the header's sliding fill sits behind the active one).
    pub(super) fn render_my_tab_pill(&self, tab: MyTab, cx: &mut Context<Self>) -> AnyElement {
        let action = [
            "tracklet::MyTab1",
            "tracklet::MyTab2",
            "tracklet::MyTab3",
            "tracklet::MyTab4",
        ][tab as usize];
        let on = self.my_ui.tab == tab;
        tab_button(("my-tab", tab as usize), tab.label(), on, cx)
            .tooltip_with_shortcut(tab.label(), crate::keymap::shortcut_for(action))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.set_my_tab(tab, cx)))
            .into_any_element()
    }
}
