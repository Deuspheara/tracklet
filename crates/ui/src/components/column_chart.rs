//! Column chart: stacked or side-by-side columns on one baseline over hairline gridlines, with a
//! y scale, an axis row (a glyph under each column, or labels at the ends) and a hover tooltip.
//! Props: `Column`s (marks bottom-to-top, tooltip lines, axis glyph, selected), plot height,
//! grouped, keyboard cursor, y-value format, `on_pick(column, mark)`.
//! States: rest, hover (slot wash and tooltip), cursor (same wash), selected (the others dim),
//! new data eases the heights at `base`; not a tab stop (hosts drive the cursor and offer the
//! same values and actions in a table).
//! Entry points: `column_chart`, `series_key`, `nice_max`.
//! Not allowed: knowing what a column stands for.
use super::list_semantics::Pressable as _;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, IntoElement, Render, SharedString, Window, div, px,
};
use std::rc::Rc;

/// Widest a single column gets (px).
const COLUMN_W: f32 = 24.;
/// Widest the hover / cursor wash behind a column gets (px).
const WASH_W: f32 = 40.;
/// Widest a column of a group gets (px).
const GROUP_W: f32 = 10.;
/// Surface gap between touching marks (px).
const GAP: f32 = 2.;
/// Gutter of the y labels (px).
const SCALE_W: f32 = 34.;
/// Height of the axis row under the plot (px).
const AXIS_H: f32 = 24.;

/// One coloured piece of a column.
#[derive(Clone)]
pub struct Mark {
    pub value: f32,
    pub color: Hsla,
}

/// One line of a column's tooltip.
#[derive(Clone)]
pub struct TipLine {
    /// Series swatch; `None` for a plain line.
    pub color: Option<Hsla>,
    pub label: SharedString,
    pub value: SharedString,
}

/// One column (a slot on the x axis).
pub struct Column {
    /// Identity of the column across data changes: heights ease from the same key.
    pub key: SharedString,
    pub marks: Vec<Mark>,
    pub title: SharedString,
    pub tip: Vec<TipLine>,
    /// Drawn under the baseline.
    pub glyph: Option<AnyElement>,
    pub selected: bool,
}

type Pick = Rc<dyn Fn(usize, Option<usize>, &mut Window, &mut App)>;
type Format = Rc<dyn Fn(f32) -> String>;

/// See the module docs.
#[derive(IntoElement)]
pub struct ColumnChart {
    id: &'static str,
    columns: Vec<Column>,
    height: f32,
    grouped: bool,
    cursor: Option<usize>,
    ends: Vec<SharedString>,
    format: Format,
    pick: Option<Pick>,
}

/// A column chart `id` of `columns`.
pub fn column_chart(id: &'static str, columns: Vec<Column>) -> ColumnChart {
    ColumnChart {
        id,
        columns,
        height: 140.,
        grouped: false,
        cursor: None,
        ends: vec![],
        format: Rc::new(|v| format!("{}", v.round())),
        pick: None,
    }
}

impl ColumnChart {
    /// Height of the plot (px).
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }
    /// Marks stand side by side instead of stacking.
    pub fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }
    /// The column the host's keyboard cursor is on.
    pub fn cursor(mut self, at: Option<usize>) -> Self {
        self.cursor = at;
        self
    }
    /// Labels spread across the axis row (used instead of per-column glyphs).
    pub fn ends(mut self, labels: Vec<SharedString>) -> Self {
        self.ends = labels;
        self
    }
    /// How y values read.
    pub fn format(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.format = Rc::new(f);
        self
    }
    /// A click on a column (`None`) or on one of its marks (its index).
    pub fn on_pick(
        mut self,
        f: impl Fn(usize, Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pick = Some(Rc::new(f));
        self
    }
}

/// The top of the y scale for a largest value `v`: a round number whose half is round too.
pub fn nice_max(v: f32) -> f32 {
    if v <= 2. {
        return 2.;
    }
    let mut unit = 1.0_f32;
    loop {
        for step in [2., 4., 6., 8., 10.] {
            if v <= step * unit {
                return step * unit;
            }
        }
        unit *= 10.;
    }
}

/// Total height a column reaches in value units.
fn reach(c: &Column, grouped: bool) -> f32 {
    let values = c.marks.iter().map(|m| m.value);
    if grouped {
        values.fold(0., f32::max)
    } else {
        values.sum()
    }
}

impl RenderOnce for ColumnChart {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let c = t.colors;
        let (id, h, grouped) = (self.id, self.height, self.grouped);
        let max = nice_max(
            self.columns
                .iter()
                .map(|col| reach(col, grouped))
                .fold(0., f32::max),
        );
        let any_selected = self.columns.iter().any(|col| col.selected);
        let scale = |v: f32, top: f32| {
            div()
                .absolute()
                .right(px(6.))
                .top(px(top))
                .text_size(t.text.micro)
                .text_color(c.text_tertiary)
                .child((self.format)(v))
        };
        let gutter = div()
            .w(px(SCALE_W))
            .flex_none()
            .h(px(h))
            .relative()
            .child(scale(max, -7.))
            .child(scale(max / 2., h / 2. - 7.))
            .child(scale(0., h - 7.));
        let grid = |top: f32, color: Hsla| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .h(px(1.))
                .bg(color)
        };
        let mut slots = div().absolute().inset_0().flex().items_end().gap(px(GAP));
        let mut axis = div().flex().gap(px(GAP)).flex_1().min_w_0();
        for (i, col) in self.columns.into_iter().enumerate() {
            let key = col.key.clone();
            let dim = any_selected && !col.selected;
            let drawn: Vec<usize> = (0..col.marks.len())
                .filter(|m| col.marks[*m].value > 0.)
                .collect();
            let top = drawn.last().copied();
            let mut bars = div()
                .flex()
                .h_full()
                .w_full()
                .max_w(px(if grouped {
                    col.marks.len().max(1) as f32 * (GROUP_W + GAP)
                } else {
                    COLUMN_W
                }))
                .when(grouped, |d| {
                    d.flex_row().items_end().justify_center().gap(px(GAP))
                })
                .when(!grouped, |d| d.flex_col().justify_end())
                .when(dim, |d| d.opacity(0.45));
            // Stacks are listed top-down: the first mark sits on the baseline.
            let order: Vec<usize> = if grouped {
                (0..col.marks.len()).collect()
            } else {
                (0..col.marks.len()).rev().collect()
            };
            for m in order {
                let mark = &col.marks[m];
                // A gap under every stacked piece but the one on the baseline.
                let gap = if !grouped && mark.value > 0. && drawn.first() != Some(&m) {
                    GAP
                } else {
                    0.
                };
                let target = if mark.value > 0. {
                    (mark.value / max * h - gap).max(2.)
                } else {
                    0.
                };
                let (color, rounded) = (mark.color, grouped || top == Some(m));
                let pick = self.pick.clone();
                let bar = div()
                    .id((SharedString::from(format!("{id}-mark-{key}")), m))
                    .silent()
                    .w_full()
                    .h_full()
                    .bg(color)
                    .when(rounded, |d| d.rounded_t(px(4.)))
                    .when_some(pick, |d, pick| {
                        d.cursor_pointer().on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            pick(i, Some(m), window, cx)
                        })
                    })
                    .when(crate::probes_enabled(), |d| {
                        d.child(crate::probe(format!("{id}-mark-{i}-{m}")))
                    });
                let radius = if grouped { GROUP_W } else { COLUMN_W };
                bars = bars.child(motion::tween(
                    (SharedString::from(format!("{id}-h-{key}")), m),
                    target,
                    motion::BASE,
                    move |now| {
                        div()
                            .w_full()
                            .max_w(px(radius))
                            .h(px(now))
                            .flex_shrink_0()
                            .mb(px(gap))
                            .overflow_hidden()
                            .child(bar)
                    },
                ));
            }
            let tip = Rc::new((col.title.clone(), col.tip.clone()));
            let pick = self.pick.clone();
            let on_cursor = self.cursor == Some(i);
            let group = SharedString::from(format!("{id}-slot-{i}"));
            // The wash stays near the column; the whole slot is the hit area.
            let wash = div()
                .h_full()
                .w_full()
                .max_w(px(WASH_W))
                .flex()
                .justify_center()
                .rounded_t(t.radii.sm)
                .when(on_cursor, |d| d.bg(c.row_selected))
                .when(!on_cursor, |d| {
                    d.group_hover(group.clone(), move |s| s.bg(c.row_hover))
                })
                .child(bars);
            slots = slots.child(
                div()
                    .id((SharedString::from(format!("{id}-col")), i))
                    .role(gpui::Role::Button)
                    .aria_label(tip.0.clone())
                    .group(group)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .justify_center()
                    .tooltip_show_delay(motion::FAST)
                    .tooltip(move |_, cx| {
                        let (title, lines) = (tip.0.clone(), tip.1.clone());
                        cx.new(|_| ChartTip { title, lines }).into()
                    })
                    .when_some(pick, |d, pick| {
                        d.cursor_pointer()
                            .on_click(move |_, window, cx| pick(i, None, window, cx))
                    })
                    .child(wash)
                    .when(crate::probes_enabled(), |d| {
                        d.child(crate::probe(format!("{id}-col-{i}")))
                    }),
            );
            if self.ends.is_empty() {
                axis = axis.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(AXIS_H))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .when(dim, |d| d.opacity(0.45))
                        .children(col.glyph),
                );
            }
        }
        if !self.ends.is_empty() {
            axis = axis
                .justify_between()
                .h(px(AXIS_H))
                .items_center()
                .text_size(t.text.micro)
                .text_color(c.text_tertiary)
                .children(self.ends);
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .pt(px(8.))
            .child(
                div().flex().w_full().child(gutter).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(h))
                        .relative()
                        .child(grid(0., c.border_subtle))
                        .child(grid(h / 2., c.border_subtle))
                        .child(grid(h - 1., c.border_strong))
                        .child(slots),
                ),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .child(div().w(px(SCALE_W)).flex_none())
                    .child(axis),
            )
    }
}

/// Legend entry: series swatch and name.
pub fn series_key(label: impl Into<SharedString>, color: Hsla, cx: &App) -> AnyElement {
    let t = theme(cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .text_size(t.text.small)
        .text_color(t.colors.text_secondary)
        .child(div().size(px(8.)).flex_none().rounded(px(2.)).bg(color))
        .child(label.into())
        .into_any_element()
}

struct ChartTip {
    title: SharedString,
    lines: Vec<TipLine>,
}

impl Render for ChartTip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let c = t.colors;
        div()
            .min_w(px(140.))
            .max_w(px(260.))
            .px(px(10.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(t.radii.sm)
            .bg(c.popover)
            .border_1()
            .border_color(c.border_strong)
            .shadow_md()
            .text_size(t.text.small)
            .child(
                div()
                    .font_weight(FontWeight(500.))
                    .text_color(c.text)
                    .child(self.title.clone()),
            )
            .children(self.lines.iter().map(|l| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(c.text_secondary)
                    .children(
                        l.color
                            .map(|k| div().size(px(8.)).flex_none().rounded(px(2.)).bg(k)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(l.label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .pl(px(8.))
                            .text_color(c.text)
                            .child(l.value.clone()),
                    )
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_tops_out_on_a_round_number_with_a_round_half() {
        for (v, top) in [
            (0., 2.),
            (1., 2.),
            (3., 4.),
            (5., 6.),
            (9., 10.),
            (11., 20.),
            (48., 60.),
            (101., 200.),
            (7_300., 8_000.),
            (10_000., 10_000.),
        ] {
            assert_eq!(nice_max(v), top, "{v}");
        }
    }

    #[test]
    fn stacks_reach_their_sum_and_groups_their_tallest() {
        let col = Column {
            key: "k".into(),
            marks: [3., 4.]
                .map(|value| Mark {
                    value,
                    color: gpui::transparent_black(),
                })
                .to_vec(),
            title: "t".into(),
            tip: vec![],
            glyph: None,
            selected: false,
        };
        assert_eq!(reach(&col, false), 7.);
        assert_eq!(reach(&col, true), 4.);
    }
}
