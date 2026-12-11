//! The panel's frame: header with the issue count and close button, tabs, selectors, and the
//! scrolling body (chart and table, a loading skeleton or the empty state).
//!
//! Owns: `render_insights_panel`.
//! Depends on: sibling parts.
use super::*;
use crate::i18n;

impl Tracklet {
    /// The whole panel at `width`.
    pub(in super::super) fn render_insights_panel(
        &mut self,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let derived = self.insights_derived();
        let count = derived.as_ref().map(|d| d.report.issues);
        let header = div()
            .h(px(39.))
            .flex_none()
            .pl(px(PAD))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .child(icon("chart-column", 14., t.colors.text_tertiary))
            .child(
                div()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(i18n::t(i18n::MAC_INSIGHTS_INSIGHTS)),
            )
            .children(count.map(|n| {
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(if n == 1 {
                        i18n::t(i18n::MAC_INSIGHTS_ONE_ISSUE).to_string()
                    } else {
                        i18n::fill(i18n::t(i18n::MAC_INSIGHTS_MANY_ISSUES), "count", n)
                    })
            }))
            .child(div().flex_1())
            .child(
                icon_btn("ins-close", "x", cx)
                    .tooltip_with_shortcut(
                        i18n::t(i18n::MAC_INSIGHTS_CLOSE_INSIGHTS),
                        crate::keymap::shortcut_for("insights::ToggleInsights"),
                    )
                    .when(ui::probes_enabled(), |d| {
                        d.child(ui::probe("ins-close".to_string()))
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.close_insights(window, cx)
                    })),
            );
        let controls = self.render_insights_controls(cx);
        let tab = self.insights.tab;
        let body: AnyElement = match derived {
            None => loading(cx),
            Some(d) if d.report.issues == 0 => self.render_insights_empty(cx),
            Some(d) => match tab {
                // The card is inset from the panel's edge and has a border.
                InsightsTab::Breakdown => {
                    self.render_insights_breakdown(&d, width - metrics::INSET - 2., cx)
                }
                InsightsTab::Trend => self.render_insights_trend(&d, cx),
            },
        };
        let key = (
            tab == InsightsTab::Trend,
            self.insights.config.slice,
            self.insights.config.measure,
            self.insights.config.segment,
        );
        let panel = div()
            .id("insights-panel")
            .key_context(i18n::t(i18n::MAC_INSIGHTS_INSIGHTS))
            .track_focus(&self.insights.panel)
            .w(px(width))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .pr(px(metrics::INSET))
            .pb(px(metrics::INSET))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("insights-panel".to_string()))
            });
        let card = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(t.radii.xl)
            .border_1()
            .border_color(t.colors.border_subtle)
            .bg(t.colors.card)
            .child(header)
            .child(controls)
            .child(ui::motion::swap(
                "insights-body",
                key,
                ui::motion::Enter::soft(),
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(body),
            ));
        Self::wire_insights_panel(panel.child(card), cx).into_any_element()
    }

    fn render_insights_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let filtered = !self.filter.is_empty();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .px(px(PAD * 2.))
            .child(icon("chart-column", 32., t.colors.text_quaternary))
            .child(
                div()
                    .text_size(t.text.body)
                    .font_weight(FontWeight(500.))
                    .text_color(t.colors.text)
                    .child(i18n::t(i18n::MAC_INSIGHTS_NO_ISSUES_TO_ANALYSE)),
            )
            .child(
                div()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .text_center()
                    .child(if filtered {
                        i18n::t(i18n::MAC_INSIGHTS_NO_ISSUE_MATCHES_THE_FILTERS_OF)
                    } else {
                        i18n::t(i18n::MAC_INSIGHTS_CHARTS_APPEAR_WHEN_THIS_VIEW_LISTS)
                    }),
            )
            .when(filtered, |d| {
                d.child(
                    div()
                        .mt(px(4.))
                        .relative()
                        .child(
                            button(
                                "ins-clear",
                                i18n::t(i18n::MAC_INSIGHTS_CLEAR_FILTERS),
                                BtnKind::Secondary,
                                false,
                                cx,
                            )
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.clear_filters(cx)),
                            ),
                        )
                        .when(ui::probes_enabled(), |d| {
                            d.child(ui::probe("ins-clear".to_string()))
                        }),
                )
            })
            .into_any_element()
    }
}

/// Placeholder while a large view is first collected.
fn loading(cx: &mut Context<Tracklet>) -> AnyElement {
    let mut col = div().flex().flex_col().gap(px(12.)).p(px(PAD));
    for (i, (w, h)) in [(90., 28.), (300., 150.), (260., 16.), (300., 16.)]
        .into_iter()
        .enumerate()
    {
        let radius = theme(cx).radii.sm;
        col = col.child(ui::skeleton(500 + i, Some(w), h, radius, cx));
    }
    col.into_any_element()
}
