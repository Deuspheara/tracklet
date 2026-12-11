//! The view bar of a page: its tabs on the left; on the right the filter, display and insights
//! buttons of an issue page, then whatever the page adds (a panel toggle).
//!
//! Owns: `render_view_bar`, `render_view_controls`, `has_view_filters`.
//! Entry points: the screens with tabs or a list of issues.
//! Depends on: `ui::view_bar`, `model_ops` (menu toggles).
use super::*;
use crate::i18n;
use crate::screens::MyTab;
use crate::screens::projects::DetailTab;

impl Tracklet {
    /// Whether the page showing lists issues that can be filtered and laid out.
    pub(crate) fn has_view_filters(&self) -> bool {
        self.detail.is_none()
            && match self.view {
                View::Team(_) | View::Board(_) | View::Saved(_) | View::Cycle(_) => true,
                View::MyIssues => self.my_ui.tab != MyTab::Activity,
                View::Project(_) => self.proj.tab == DetailTab::Issues,
                View::Gallery => true,
                _ => false,
            }
    }

    /// Filter, display and insights, for the pages that have them.
    pub(crate) fn render_view_controls(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme(cx);
        let mut out = vec![];
        if self.has_view_filters() {
            let filtering = !self.filter.is_empty();
            out.push(
                ui::bar_button("filter-btn", "list-filter", filtering, cx)
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_LISTS_FILTER3),
                        crate::keymap::shortcut_for("fx::OpenFilter"),
                    )
                    .child(anchor_probe("fx-filter-btn"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_filter_menu(window, cx)
                    }))
                    .into_any_element(),
            );
            let dirty = self.fx.display != self.display_baseline();
            out.push(
                ui::bar_button("display-btn", "sliders-horizontal", false, cx)
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_LISTS_DISPLAY),
                        crate::keymap::shortcut_for("fx::OpenDisplay"),
                    )
                    .child(anchor_probe("fx-display-btn"))
                    // The options differ from the page's default.
                    .when(dirty, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(0.))
                                .right(px(0.))
                                .size(px(6.))
                                .rounded_full()
                                .bg(t.colors.accent),
                        )
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_display_popover(window, cx)
                    }))
                    .into_any_element(),
            );
        }
        if self.insights_available() {
            let on = self.insights.open;
            out.push(
                ui::bar_button("insights-toggle", "chart-column", on, cx)
                    .tooltip_with_shortcut(
                        if on {
                            i18n::t(i18n::MAC_LISTS_HIDE_INSIGHTS)
                        } else {
                            i18n::t(i18n::MAC_LISTS_INSIGHTS)
                        },
                        crate::keymap::shortcut_for("insights::ToggleInsights"),
                    )
                    .child(ui::trigger_bounds("insights-toggle"))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_insights(false, window, cx)
                    }))
                    .into_any_element(),
            );
        }
        out
    }

    /// `tabs` on the left, the view's controls and then `extra` on the right.
    pub(crate) fn render_view_bar(
        &mut self,
        tabs: Option<AnyElement>,
        extra: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let controls = self.render_view_controls(cx);
        ui::view_bar()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    // Room for the focus ring of the first tab.
                    .px(px(2.))
                    .children(tabs),
            )
            .children(controls)
            .children(extra)
            .into_any_element()
    }
}
