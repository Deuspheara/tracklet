//! One chart card of a dashboard: its title, the selects that choose what it counts and how,
//! and the drawing.
//!
//! Owns: `render_dashboard_tile`, `tile_key`.
//! States: chart, figure, empty.
//! Depends on: `insights::Look` (colours and glyphs), `ui::column_chart`.
use super::state::{DashMenu, TileData, TilePick};
use super::*;
use crate::data::insights::{Key, Report, Trend};
use crate::data::{Tile, TileKind};
use crate::i18n;
use crate::screens::insights::Look;
use gpui::SharedString;
use ui::{Column, Mark, TipLine, column_chart, series_key};

/// Most columns drawn; the rest fold into "Other".
const MAX_COLUMNS: usize = 10;
/// Plot height (px).
const PLOT_H: f32 = 140.;
/// Height of the drawing area, whatever it draws (px).
const BODY_H: f32 = 232.;

/// Element and anchor key of a control of the tile shown at `i`.
pub(super) fn tile_key(i: usize, pick: TilePick) -> String {
    let what = match pick {
        TilePick::Kind => "kind",
        TilePick::Scope => "scope",
        TilePick::Measure => "measure",
        TilePick::Slice => "slice",
        TilePick::Segment => "segment",
        TilePick::More => "more",
    };
    format!("dash-{i}-{what}")
}

impl Tracklet {
    pub(super) fn render_dashboard_tile(
        &mut self,
        i: usize,
        tile: &Tile,
        data: &TileData,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let l = self.lookup.clone();
        let more_key = tile_key(i, TilePick::More);
        let more = ui::icon_btn(SharedString::from(more_key.clone()), "ellipsis", cx)
            .accessibility_label(i18n::t(i18n::MAC_DASHBOARDS_CHART_ACTIONS))
            .relative()
            .child(ui::trigger_bounds(more_key.clone()))
            .when(ui::probes_enabled(), |d| d.child(ui::probe(more_key)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.toggle_dashboard_menu(DashMenu::Tile(i, TilePick::More), cx)
            }));
        let mut selects = vec![(TilePick::Kind, tile.kind.name().to_string())];
        selects.push((TilePick::Scope, tile.scope.name(&l)));
        if tile.kind != TileKind::Trend {
            selects.push((TilePick::Measure, tile.measure.name().into()));
        }
        if tile.kind == TileKind::Columns {
            selects.push((
                TilePick::Slice,
                i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_BY), "name", tile.slice.name()),
            ));
            // Medians do not stack.
            if !tile.measure.is_duration() {
                let split = tile.config().effective_segment();
                let label = split.map_or(i18n::t(i18n::MAC_DASHBOARDS_NO_SPLIT).into(), |s| {
                    i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_SPLIT), "name", s.name())
                });
                selects.push((TilePick::Segment, label));
            }
        }
        let selects: Vec<AnyElement> = selects
            .into_iter()
            .map(|(pick, label)| {
                let menu = DashMenu::Tile(i, pick);
                let open = self.dash.menu == Some(menu);
                let key = tile_key(i, pick);
                select_button(SharedString::from(key.clone()), label, None, open, cx)
                    .relative()
                    .child(ui::trigger_bounds(key.clone()))
                    .when(ui::probes_enabled(), |d| d.child(ui::probe(key)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_dashboard_menu(menu, cx)
                    }))
                    .into_any_element()
            })
            .collect();
        let body = match data {
            TileData::Columns(r) if r.issues > 0 => self.dashboard_columns(tile, r, cx),
            TileData::Number(r) if r.issues > 0 => dashboard_figure(tile, r, cx),
            TileData::Trend(trend) if !trend.periods.is_empty() => dashboard_trend(trend, cx),
            _ => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(i18n::t(i18n::MAC_DASHBOARDS_NO_ISSUES_TO_CHART))
                .into_any_element(),
        };
        div()
            .id(("dash-tile", i))
            .size_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(t.radii.lg)
            .border_1()
            .border_color(t.colors.border_subtle)
            .bg(t.colors.raised)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(600.))
                            .text_color(t.colors.text)
                            .child(tile.title(&l)),
                    )
                    .child(more),
            )
            .child(div().flex().flex_wrap().gap(px(6.)).children(selects))
            .child(
                div()
                    .h(px(BODY_H))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .overflow_hidden()
                    .child(body),
            )
            .into_any_element()
    }

    /// One column per value, stacked by segment, with the legend of the segments.
    fn dashboard_columns(
        &mut self,
        tile: &Tile,
        report: &Report,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (measure, slice) = (tile.measure, tile.slice);
        let segment = tile.config().effective_segment();
        let slots = segment
            .map(|s| self.dash.colours.assign(s, &report.segments))
            .unwrap_or_default();
        let look = Look::new(segment.unwrap_or(slice), slots, cx);
        let primary = theme(cx).chart().primary;
        let shown = if report.buckets.len() > MAX_COLUMNS {
            MAX_COLUMNS - 1
        } else {
            report.buckets.len()
        };
        let mut columns = vec![];
        for (i, b) in report.buckets[..shown].iter().enumerate() {
            let name = b.key.label(slice, &self.lookup);
            let mut marks = vec![];
            let mut tip = vec![];
            match segment {
                Some(seg) => {
                    for part in &b.parts {
                        let color = look.color(part.key).unwrap_or(look.other());
                        marks.push(Mark {
                            value: part.value as f32,
                            color,
                        });
                        tip.push(TipLine {
                            color: Some(color),
                            label: part.key.label(seg, &self.lookup).into(),
                            value: measure.format(part.value).into(),
                        });
                    }
                }
                None => {
                    let value = b.value.unwrap_or(0.);
                    marks.push(Mark {
                        value: value as f32,
                        color: primary,
                    });
                    tip.push(TipLine {
                        color: None,
                        label: measure.name().into(),
                        value: b
                            .value
                            .map_or("\u{2014}".into(), |v| measure.format(v))
                            .into(),
                    });
                }
            }
            columns.push(Column {
                key: format!("{i}").into(),
                marks,
                title: name.into(),
                tip,
                glyph: Some(self.insights_glyph(slice, b.key, cx)),
                selected: false,
            });
        }
        let folded = report.buckets.len() - shown;
        // A median of medians means nothing: durations list what fits.
        if folded > 0 && !measure.is_duration() {
            let value: f64 = report.buckets[shown..].iter().filter_map(|b| b.value).sum();
            columns.push(Column {
                key: "other".into(),
                marks: vec![Mark {
                    value: value as f32,
                    color: look.other(),
                }],
                title: i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_COUNT_OTHERS), "count", folded)
                    .into(),
                tip: vec![TipLine {
                    color: None,
                    label: measure.name().into(),
                    value: measure.format(value).into(),
                }],
                glyph: None,
                selected: false,
            });
        }
        let legend = segment.map(|seg| {
            let named: Vec<(Key, Hsla)> = report
                .segments
                .iter()
                .filter_map(|k| Some((*k, look.color(*k)?)))
                .collect();
            let other = named.len() < report.segments.len();
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(12.))
                .gap_y(px(4.))
                .children(
                    named
                        .into_iter()
                        .map(|(k, c)| series_key(k.label(seg, &self.lookup), c, cx)),
                )
                .children(
                    other
                        .then(|| series_key(i18n::t(i18n::MAC_DASHBOARDS_OTHER), look.other(), cx)),
                )
        });
        let chart = column_chart("dash-columns", columns)
            .height(PLOT_H)
            .format(move |v| measure.format(v as f64));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(chart)
            .children(legend)
            .into_any_element()
    }
}

/// The measure over all the tile's issues, large.
fn dashboard_figure(tile: &Tile, report: &Report, cx: &mut Context<Tracklet>) -> AnyElement {
    let t = theme(cx);
    let value = report
        .total
        .map_or("\u{2014}".into(), |v| tile.measure.format(v));
    let over = match report.issues {
        1 => i18n::t(i18n::MAC_DASHBOARDS_OVER1_ISSUE).to_string(),
        n => i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_OVER_ISSUES), "count", n),
    };
    let caption = if tile.measure.is_duration() {
        i18n::fill(
            &i18n::fill(i18n::t(i18n::MAC_DASHBOARDS_MEDIAN_CAPTION), "over", over),
            "count",
            report.samples,
        )
    } else {
        over
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(48.))
                .line_height(px(56.))
                .font_weight(FontWeight(600.))
                .text_color(t.colors.text)
                .child(value),
        )
        .child(
            div()
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(caption),
        )
        .into_any_element()
}

/// Created and completed per period, side by side.
fn dashboard_trend(trend: &Trend, cx: &mut Context<Tracklet>) -> AnyElement {
    let chart = theme(cx).chart();
    let (made, closed) = (chart.series[0], chart.series[1]);
    let unit = trend.unit;
    let line = |color, label: &str, v: usize| TipLine {
        color: Some(color),
        label: label.to_string().into(),
        value: v.to_string().into(),
    };
    let columns = trend
        .periods
        .iter()
        .map(|p| Column {
            key: format!("{}", p.start).into(),
            marks: vec![
                Mark {
                    value: p.created as f32,
                    color: made,
                },
                Mark {
                    value: p.completed as f32,
                    color: closed,
                },
            ],
            title: unit.label(p.start).into(),
            tip: vec![
                line(made, i18n::t(i18n::MAC_DASHBOARDS_CREATED), p.created),
                line(closed, i18n::t(i18n::MAC_DASHBOARDS_COMPLETED), p.completed),
            ],
            glyph: None,
            selected: false,
        })
        .collect();
    let ends = [trend.periods.first(), trend.periods.last()]
        .into_iter()
        .flatten()
        .map(|p| unit.label(p.start).into())
        .collect();
    let legend = div()
        .flex()
        .gap(px(12.))
        .child(series_key(
            i18n::fill(
                i18n::t(i18n::MAC_DASHBOARDS_COUNT_CREATED),
                "count",
                trend.created,
            ),
            made,
            cx,
        ))
        .child(series_key(
            i18n::fill(
                i18n::t(i18n::MAC_DASHBOARDS_COUNT_COMPLETED),
                "count",
                trend.completed,
            ),
            closed,
            cx,
        ));
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            column_chart("dash-trend", columns)
                .height(PLOT_H)
                .grouped()
                .ends(ends),
        )
        .child(legend)
        .into_any_element()
}
