//! The values of the breakdown as a table: one row per value, its segments when expanded.
//! Clicking a row (or `↵` on the cursor) filters the view; the same again undoes it.
//!
//! Owns: `render_insights_table`, `table_frame`, `table_head`, `figure`.
//! Depends on: `look`, `keys`.
use super::look::Look;
use super::*;
use crate::data::insights::Measure;
use crate::i18n;
use gpui::{Div, Stateful};

/// Row height (px).
const ROW_H: f32 = 30.;
/// Width of the value and share columns (px).
const VALUE_W: f32 = 64.;
const SHARE_W: f32 = 52.;
/// Width of the segment caret slot (px).
const CARET_W: f32 = 16.;

/// A right-aligned figure column.
pub(super) fn figure(text: String, width: f32, color: Hsla) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .flex()
        .justify_end()
        .whitespace_nowrap()
        .text_color(color)
        .child(text)
}

/// Column captions of a table; `lead` is the width in front of the first one.
pub(super) fn table_head(
    lead: f32,
    name: &str,
    columns: &[(String, f32)],
    cx: &mut Context<Tracklet>,
) -> AnyElement {
    let t = theme(cx);
    div()
        .h(px(28.))
        .flex_none()
        .mx(px(PAD - 8.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(t.colors.border_subtle)
        .text_size(t.text.small)
        .text_color(t.colors.text_tertiary)
        .child(div().flex_1().pl(px(lead)).child(name.to_string()))
        .children(
            columns
                .iter()
                .map(|(c, w)| figure(c.clone(), *w, t.colors.text_tertiary)),
        )
        .into_any_element()
}

impl Tracklet {
    /// The scrolling body: `head` (headline, chart, legend, captions) then the rows, all in one
    /// keyboard-focusable column, with the key hint pinned underneath.
    pub(super) fn table_frame(
        &mut self,
        head: Vec<AnyElement>,
        rows: Vec<AnyElement>,
        hint: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        self.insights.first_line = head.len();
        let scroll = div()
            .id("ins-table")
            .key_context("InsightsTable")
            .track_focus(&self.insights.focus)
            .track_scroll(&self.insights.scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pb(px(8.))
            .children(head)
            .children(rows);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(Self::wire_insights_table(scroll, cx).with_scrollbar_for(&self.insights.scroll))
            .child(
                div()
                    .h(px(28.))
                    .flex_none()
                    .px(px(PAD))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(t.colors.border_subtle)
                    .text_size(t.text.micro)
                    .text_color(t.colors.text_tertiary)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(hint),
            )
            .into_any_element()
    }

    /// The frame of one table row: cursor, hover and filtered states.
    pub(super) fn table_row_base(
        &self,
        index: usize,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = theme(cx);
        let cursor = self.insights.cursor == Some(index);
        div()
            .id(("ins-row", index))
            .h(px(ROW_H))
            .flex_none()
            .mx(px(PAD - 8.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(t.radii.sm)
            .text_size(t.text.small)
            .text_color(t.colors.text_secondary)
            .when(selected, |d| d.bg(t.colors.accent_soft))
            .when(cursor, |d| d.bg(t.colors.row_selected))
            .when(!cursor, |d| d.hover_bg(t.colors.row_hover, t.radii.sm))
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe(format!("ins-row-{index}")))
            })
    }

    pub(super) fn render_insights_table(
        &mut self,
        d: &Derived,
        look: &Look,
        mut head: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let report = d.report.clone();
        let (measure, slice) = (d.config.measure, d.config.slice);
        let segment = d.config.effective_segment();
        let value_name = match measure {
            Measure::Count => i18n::t(i18n::MAC_INSIGHTS_ISSUES),
            Measure::Estimate => i18n::t(i18n::MAC_INSIGHTS_POINTS),
            _ => i18n::t(i18n::MAC_INSIGHTS_MEDIAN),
        };
        let share_name = if measure.is_duration() {
            i18n::t(i18n::MAC_INSIGHTS_ISSUES)
        } else {
            i18n::t(i18n::MAC_INSIGHTS_SHARE)
        };
        head.push(table_head(
            if segment.is_some() { CARET_W + 8. } else { 0. },
            slice.name(),
            &[(value_name.into(), VALUE_W), (share_name.into(), SHARE_W)],
            cx,
        ));
        let total = report.total.unwrap_or(0.);
        let share = |v: f64, of: f64| {
            if of > 0. {
                format!("{}%", (v / of * 100.).round() as i64)
            } else {
                "\u{2014}".into()
            }
        };
        let mut rows = vec![];
        for (i, line) in lines(&report, self.insights.expanded)
            .into_iter()
            .enumerate()
        {
            let bucket = &report.buckets[line.bucket];
            let row = match (line.part, segment) {
                (Some(p), Some(seg)) => {
                    let part = &bucket.parts[p];
                    let color = look.color(part.key).unwrap_or_else(|| look.other());
                    let selected = self.insights_selected(slice, bucket.key)
                        && self.insights_selected(seg, part.key);
                    self.table_row_base(i, selected, cx)
                        .pressable_selected(part.key.label(seg, &self.lookup), selected)
                        .pl(px(8. + CARET_W + 22.))
                        .child(div().size(px(8.)).flex_none().rounded(px(2.)).bg(color))
                        .child(
                            ui::truncate_with_tooltip(
                                ("ins-part-label", i),
                                part.key.label(seg, &self.lookup),
                                t.text.small,
                            )
                            .flex_1(),
                        )
                        .child(figure(measure.format(part.value), VALUE_W, t.colors.text))
                        .child(figure(
                            share(part.value, bucket.value.unwrap_or(0.)),
                            SHARE_W,
                            t.colors.text_tertiary,
                        ))
                }
                _ => {
                    let selected = self.insights_selected(slice, bucket.key);
                    let open = self.insights.expanded == Some(bucket.key);
                    let key = bucket.key;
                    let caret = segment.map(|_| {
                        div()
                            .id(("ins-caret", i))
                            .size(px(CARET_W))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(t.radii.sm)
                            .cursor_pointer()
                            .hover_bg(t.colors.control_active, t.radii.sm)
                            .child(ui::disclosure_caret(
                                ("ins-caret-turn", i),
                                open,
                                12.,
                                t.colors.text_tertiary,
                            ))
                            .when(ui::probes_enabled(), |d| {
                                d.child(ui::probe(format!("ins-caret-{i}")))
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.set_insights_expanded((!open).then_some(key), cx);
                            }))
                    });
                    let caret = caret.map(|c| {
                        ui::disclosure_semantics(c, i18n::t(i18n::MAC_INSIGHTS_SEGMENTS), open)
                    });
                    let value = bucket
                        .value
                        .map_or("\u{2014}".into(), |v| measure.format(v));
                    let second = if measure.is_duration() {
                        bucket.issues.to_string()
                    } else {
                        share(bucket.value.unwrap_or(0.), total)
                    };
                    self.table_row_base(i, selected, cx)
                        .pressable_selected(key.label(slice, &self.lookup), selected)
                        .children(caret)
                        .child(self.insights_glyph(slice, key, cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(ui::truncate_with_tooltip(
                                    ("ins-label", i),
                                    key.label(slice, &self.lookup),
                                    t.text.small,
                                ))
                                .when(selected, |d| {
                                    d.child(div().flex_none().child(icon(
                                        "filter",
                                        12.,
                                        t.colors.accent,
                                    )))
                                }),
                        )
                        .child(figure(value, VALUE_W, t.colors.text))
                        .child(figure(second, SHARE_W, t.colors.text_tertiary))
                }
            };
            let derived = d.clone();
            rows.push(
                row.cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.insights_pick(&derived, line, cx);
                    }))
                    .into_any_element(),
            );
        }
        let hint = if segment.is_some() {
            i18n::t(i18n::MAC_INSIGHTS_HINT_SEGMENTS)
        } else {
            i18n::t(i18n::MAC_INSIGHTS_HINT_UNDO)
        };
        self.table_frame(head, rows, hint, cx)
    }
}
