//! The tabs (Breakdown / Over time) and the three selectors with their menus.
//!
//! Owns: `render_insights_controls`. Menus are `ui::nav_menu`s.
//! Depends on: `actions`.
use super::*;
use crate::data::insights::{Dimension, Measure};
use crate::i18n;
use crate::screens::shared::popover::{dismiss_with, trigger};

/// Width of the caption in front of a selector (px).
const CAPTION_W: f32 = 76.;
/// Selector menu width (px).
const MENU_W: f32 = 208.;

/// Bounds key of a selector.
fn trigger_key(c: Choice) -> &'static str {
    match c {
        Choice::Measure => "ins-measure",
        Choice::Slice => "ins-slice",
        Choice::Segment => "ins-segment",
    }
}

/// One entry of a selector menu: label, whether it is the current one, and what picking it does.
type Entry = (
    &'static str,
    bool,
    Box<dyn Fn(&mut Tracklet, &mut Context<Tracklet>)>,
);

impl Tracklet {
    pub(super) fn render_insights_controls(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.insights.tab;
        let tabs = [
            (
                "ins-tab-breakdown",
                i18n::t(i18n::MAC_INSIGHTS_BREAKDOWN),
                InsightsTab::Breakdown,
            ),
            (
                "ins-tab-trend",
                i18n::t(i18n::MAC_INSIGHTS_OVER_TIME),
                InsightsTab::Trend,
            ),
        ];
        let mut bar = segmented_bar("seg-insights", cx);
        for (id, label, to) in tabs {
            bar = bar.child(
                segment(id, label, tab == to, cx)
                    .tooltip_with_shortcut(label, Some("T"))
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_insights_tab(to, cx)
                    })),
            );
        }
        let mut col = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(PAD))
            .pt(px(12.))
            .pb(px(6.))
            .child(div().flex().pb(px(4.)).child(bar));
        if tab == InsightsTab::Breakdown {
            let cfg = self.insights.config;
            let segment = match cfg.effective_segment() {
                Some(d) => d.name(),
                None if cfg.measure.is_duration() => i18n::t(i18n::MAC_INSIGHTS_NOT_FOR_DURATIONS),
                None => i18n::t(i18n::MAC_INSIGHTS_NONE),
            };
            col = col
                .child(self.render_selector(
                    Choice::Measure,
                    i18n::t(i18n::MAC_INSIGHTS_MEASURE),
                    cfg.measure.name(),
                    "M",
                    cx,
                ))
                .child(self.render_selector(
                    Choice::Slice,
                    i18n::t(i18n::MAC_INSIGHTS_SLICE_BY),
                    cfg.slice.name(),
                    "S",
                    cx,
                ))
                .child(self.render_selector(
                    Choice::Segment,
                    i18n::t(i18n::MAC_INSIGHTS_SEGMENT),
                    segment,
                    "B",
                    cx,
                ))
                .children(shared::popover::leaving(
                    self,
                    cx,
                    "insights-menu",
                    |t| t.insights.menu,
                    |t, v| t.insights.menu = v,
                    |t, cx| t.render_selector_menu(cx),
                ));
        }
        col.into_any_element()
    }

    fn render_selector(
        &mut self,
        choice: Choice,
        caption: &'static str,
        value: &'static str,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let id = trigger_key(choice);
        let disabled = choice == Choice::Segment && self.insights.config.measure.is_duration();
        let open = self.insights.menu == Some(choice);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .w(px(CAPTION_W))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(caption),
            )
            .child(
                select_button(id, value, None, open, cx)
                    .h(px(metrics::CONTROL_H))
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .when(disabled, |d| d.opacity(0.4).cursor_default())
                    .when(!disabled, |d| {
                        d.tooltip_with_shortcut(caption, Some(key))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.choose_insights(choice, cx)
                            }))
                    })
                    .child(ui::trigger_bounds(id))
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(id.to_string()))),
            )
            .into_any_element()
    }

    fn selector_entries(&self, choice: Choice) -> Vec<Entry> {
        let cfg = self.insights.config;
        let mut out: Vec<Entry> = vec![];
        match choice {
            Choice::Measure => {
                for m in Measure::ALL {
                    out.push((
                        m.name(),
                        cfg.measure == m,
                        Box::new(move |t, cx| t.set_insights_measure(m, cx)),
                    ));
                }
            }
            Choice::Slice => {
                for d in Dimension::ALL {
                    out.push((
                        d.name(),
                        cfg.slice == d,
                        Box::new(move |t, cx| t.set_insights_config(|c| c.slice = d, cx)),
                    ));
                }
            }
            Choice::Segment => {
                out.push((
                    i18n::t(i18n::MAC_INSIGHTS_NONE),
                    cfg.segment.is_none(),
                    Box::new(|t, cx| t.set_insights_config(|c| c.segment = None, cx)),
                ));
                for d in Dimension::ALL.into_iter().filter(|d| *d != cfg.slice) {
                    out.push((
                        d.name(),
                        cfg.segment == Some(d),
                        Box::new(move |t, cx| t.set_insights_config(|c| c.segment = Some(d), cx)),
                    ));
                }
            }
        }
        out
    }

    fn render_selector_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let choice = self.insights.menu?;
        let anchor = trigger(cx, trigger_key(choice))?;
        let name = match choice {
            Choice::Measure => i18n::t(i18n::MAC_INSIGHTS_MEASURE),
            Choice::Slice => i18n::t(i18n::MAC_INSIGHTS_SLICE),
            Choice::Segment => i18n::t(i18n::MAC_INSIGHTS_SEGMENT),
        };
        let t = theme(cx);
        let items: Vec<ui::NavItem> = self
            .selector_entries(choice)
            .into_iter()
            .enumerate()
            .map(|(i, (label, on, pick))| {
                let row = ui::menu_row(("ins-option", i), false, cx)
                    .child(div().flex_1().child(label))
                    .when(on, |d| d.child(icon("check", 14., t.colors.text_secondary)));
                let run = dismiss_with(cx, move |this, _, cx| {
                    this.insights.menu = None;
                    pick(this, cx);
                });
                ui::NavItem::new(row, run).choice(on).label(label)
            })
            .collect();
        Some(
            ui::nav_menu("insights-menu", name, anchor, popover_shell(MENU_W, cx))
                .items(items)
                .on_close(dismiss_with(cx, |this, _, cx| {
                    this.insights.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        )
    }
}
