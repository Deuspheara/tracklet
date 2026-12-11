//! What the location bar shows for an open issue: beside its identifier the blocked badge, the
//! issue menu, the agent button and who else is looking; at the right end its place in the list
//! and previous / next.
//!
//! Owns: `render_issue_bar_lead`, `render_issue_bar_actions`.
//! Entry points: `shell/page_actions.rs`.
//! Depends on: `app/actions/{navigation,agents}`.
use super::*;
use crate::i18n;

impl Tracklet {
    /// Beside the identifier.
    pub(crate) fn render_issue_bar_lead(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx);
        let Some(issue) = self
            .sync
            .read(|c| c.pool.get(ModelKind::Issue, id).cloned())
        else {
            return vec![];
        };
        let viewers = self.issue_facts(id, issue, self.lookup.clone()).viewers;
        let mut out =
            vec![
                icon_btn("issue-more", "ellipsis", cx)
                    .relative()
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_ISSUES_ISSUE_ACTIONS),
                        crate::keymap::shortcut_in("IssueDetail", "issue::OpenIssueMenu"),
                    )
                    .child(ui::anchor_probe("issue-more"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_issue_menu(window, cx)
                    }))
                    .into_any_element(),
            ];
        if let Some(tool) = self.default_agent() {
            out.push(
                icon_btn("issue-agent", "bot", cx)
                    .relative()
                    .child(ui::anchor_probe("issue-agent"))
                    .tooltip_with_shortcut(
                        i18n::fill(
                            i18n::t(i18n::MAC_ISSUES_START_ON_ISSUE),
                            "tool",
                            tool.name(),
                        ),
                        crate::keymap::shortcut_in("IssueDetail", "tracklet::StartAgent"),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.start_agent(None, window, cx)
                    }))
                    .into_any_element(),
            );
        }
        if self.blocked_issue_ids().contains(&id) {
            out.push(
                div()
                    .id("blocked-badge")
                    .ml(px(6.))
                    .h(px(20.))
                    .px(px(6.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .rounded_full()
                    .bg(t.colors.control)
                    .text_size(t.text.small)
                    .text_color(t.colors.warn)
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_ISSUES_BLOCKED_BY_AN_UNFINISHED_ISSUE),
                        None,
                    )
                    .child(icon("relation-blocks", 12., t.colors.warn))
                    .child(i18n::t(i18n::MAC_ISSUES_BLOCKED))
                    .into_any_element(),
            );
        }
        out.extend(
            viewers
                .into_iter()
                .map(|v| chip(v, t.colors.info, cx).into_any_element()),
        );
        out
    }

    /// At the right end: where the issue stands in the list, and the ways to its neighbours.
    pub(crate) fn render_issue_bar_actions(
        &mut self,
        id: Uuid,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx);
        let pos = self
            .query
            .ids()
            .iter()
            .position(|x| *x == id)
            .map_or(0, |p| p + 1);
        let total = self.query.ids().len();
        let nav_btn = |bid: &'static str,
                       name: &'static str,
                       tp: &'static str,
                       key: Option<&'static str>,
                       delta: isize,
                       cx: &mut Context<Self>| {
            ui::bare_button(bid, name, false, cx)
                .child(ui::trigger_bounds(bid))
                .tooltip_with_shortcut(tp, key)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.select_delta(delta, cx);
                    if let Some(i) = this.current_id() {
                        this.open_detail(i, window, cx);
                    }
                }))
                .into_any_element()
        };
        vec![
            div()
                .flex_none()
                .mr(px(4.))
                .whitespace_nowrap()
                .text_size(t.text.small)
                .flex()
                .gap(px(4.))
                .text_color(t.colors.text_tertiary)
                .child(pos.to_string())
                .child(
                    div()
                        .text_color(t.colors.text_quaternary)
                        .child(format!("/ {total}")),
                )
                .into_any_element(),
            nav_btn(
                "next-issue",
                "arrow-down",
                i18n::t(i18n::MAC_ISSUES_NEXT_ISSUE),
                Some("⌥↓"),
                1,
                cx,
            ),
            nav_btn(
                "prev-issue",
                "arrow-up",
                i18n::t(i18n::MAC_ISSUES_PREVIOUS_ISSUE),
                Some("⌥↑"),
                -1,
                cx,
            ),
        ]
    }
}
