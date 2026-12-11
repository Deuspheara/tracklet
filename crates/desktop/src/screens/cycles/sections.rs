//! Cycle list rows: status pill and the per-cycle row with progress.
//! Owns: `status_pill`, `render_cycle_row`.
//! Depends on: `state`, `scope_chart` for the chart card.
use super::*;
use crate::i18n;
use ui::HoverRowExt as _;

impl Tracklet {
    /// Current / Upcoming / Past pill.
    pub(super) fn status_pill(&self, st: CycleStatus, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let (label, col) = match st {
            CycleStatus::Current => (i18n::t(i18n::MAC_CYCLES_CURRENT), t.colors.accent),
            CycleStatus::Upcoming => (i18n::t(i18n::MAC_CYCLES_UPCOMING), t.colors.text_secondary),
            CycleStatus::Past => (i18n::t(i18n::MAC_CYCLES_DONE), t.colors.text_tertiary),
        };
        div()
            .h(px(20.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded_full()
            .text_size(t.text.small)
            .font_weight(FontWeight(500.))
            .text_color(col)
            .bg(if st == CycleStatus::Current {
                t.colors.accent_soft
            } else {
                t.colors.control
            })
            .child(label)
            .into_any_element()
    }

    /// One cycle row with progress and chart card.
    pub(super) fn render_cycle_row(
        &mut self,
        i: usize,
        r: &CRow,
        show_team: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let cid = r.id;
        let frac = r.frac();
        div()
            .id(("cycle", i + r.status as usize * 1000))
            .pressable(r.name.clone())
            .h(px(56.))
            .flex_none()
            .pl(px(24.))
            .pr(px(20.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .hover_row(cx)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_view(View::Cycle(cid), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, _, cx| {
                    ui::claim_right_click();
                    this.proj.cycle_menu = Some(cid);
                    cx.notify();
                }),
            )
            .child(icon(
                "refresh-cw",
                16.,
                if r.status == CycleStatus::Current {
                    t.colors.accent
                } else {
                    t.colors.text_tertiary
                },
            ))
            .child(
                div()
                    .w(px(220.))
                    .flex_none()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(if show_team {
                                format!("{} · {}", self.cycle_team_key(r.team), r.name)
                            } else {
                                r.name.clone()
                            }),
                    )
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_tertiary)
                            .child(format!("{} - {}", fmt_day(r.starts), fmt_day(r.ends))),
                    ),
            )
            .child(self.status_pill(r.status, cx))
            .child(div().flex_1())
            .child(
                div()
                    .w(px(120.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(progress_bar("cycle-progress", frac, 80., 4., cx))
                    .child(
                        div()
                            .text_size(t.text.small)
                            .text_color(t.colors.text_secondary)
                            .child(format!("{}%", (frac * 100.).round() as i64)),
                    ),
            )
            .child(
                div()
                    .w(px(72.))
                    .flex_none()
                    .text_size(t.text.small)
                    .text_color(t.colors.text_tertiary)
                    .child(if r.total == 1 {
                        i18n::t(i18n::MAC_CYCLES_ONE_ISSUE).to_string()
                    } else {
                        i18n::fill(i18n::t(i18n::MAC_CYCLES_N_ISSUES), "n", r.total)
                    }),
            )
            .child(
                div()
                    .id(("cycle-more", i + r.status as usize * 1000))
                    .pressable(i18n::t(i18n::MAC_CYCLES_CYCLE_ACTIONS))
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .hover_bg(t.colors.control_active, t.radii.pill)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.proj.cycle_menu = Some(cid);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(ui::trigger_bounds(format!("cycle-more-{cid}")))
                    .child(icon("ellipsis", 16., t.colors.text_tertiary)),
            )
            .into_any_element()
    }
}
