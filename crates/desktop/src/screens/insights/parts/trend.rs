//! The time series: created vs completed per day, week or month, as grouped columns and a
//! table (newest first). Completion dates come from issue history; what lacks them is said.
//!
//! Owns: `render_insights_trend`.
//! Depends on: `table` (frame and rows), `ui::column_chart`.
use super::breakdown::headline;
use super::table::{figure, table_head};
use super::*;
use crate::i18n;
use ui::{Column, Mark, TipLine, column_chart, series_key};

/// Plot height (px).
const PLOT_H: f32 = 140.;
/// Width of the two figure columns (px).
const FIGURE_W: f32 = 80.;

/// What the figures leave out.
fn notes(trend: &crate::data::insights::Trend) -> Vec<String> {
    let mut v = vec![];
    if trend.undated > 0 {
        v.push(match trend.undated {
            1 => i18n::t(i18n::MAC_INSIGHTS_ONE_UNDATED).into(),
            n => i18n::fill(i18n::t(i18n::MAC_INSIGHTS_MANY_UNDATED), "count", n),
        });
    }
    if trend.earlier > 0 {
        let text = i18n::fill(
            i18n::t(i18n::MAC_INSIGHTS_OLDER_ACTIVITY),
            "count",
            trend.earlier,
        );
        v.push(i18n::fill(&text, "unit", trend.unit.name()));
    }
    v
}

impl Tracklet {
    pub(super) fn render_insights_trend(
        &mut self,
        d: &Derived,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let chart = t.chart();
        let (made, closed) = (chart.series[0], chart.series[1]);
        let trend = d.trend.clone();
        let unit = trend.unit;
        let top = headline(
            format!("{} / {}", trend.created, trend.completed),
            i18n::fill(
                i18n::t(i18n::MAC_INSIGHTS_CREATED_COMPLETED_BY),
                "unit",
                unit.name(),
            ),
            cx,
        );
        let n = trend.periods.len();
        let columns = trend
            .periods
            .iter()
            .map(|p| {
                let line = |color, label: &str, v: usize| TipLine {
                    color: Some(color),
                    label: label.to_string().into(),
                    value: v.to_string().into(),
                };
                Column {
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
                        line(made, i18n::t(i18n::MAC_INSIGHTS_CREATED), p.created),
                        line(closed, i18n::t(i18n::MAC_INSIGHTS_COMPLETED), p.completed),
                    ],
                    glyph: None,
                    selected: false,
                }
            })
            .collect();
        let short = |i: usize| -> gpui::SharedString {
            let start = trend.periods[i].start;
            match unit {
                Unit::Week => fmt_day(start).into(),
                _ => unit.label(start).into(),
            }
        };
        let ends = match n {
            0 => vec![],
            1 => vec![short(0)],
            2..=4 => vec![short(0), short(n - 1)],
            _ => vec![short(0), short(n / 2), short(n - 1)],
        };
        let graph = div().flex_none().w_full().px(px(PAD)).pb(px(4.)).child(
            column_chart("insights-trend", columns)
                .height(PLOT_H)
                .grouped()
                .ends(ends)
                // The cursor walks the table, which lists the newest first.
                .cursor(self.insights.cursor.filter(|c| *c < n).map(|c| n - 1 - c)),
        );
        let legend = div()
            .flex_none()
            .flex()
            .gap(px(12.))
            .px(px(PAD))
            .pb(px(8.))
            .child(series_key(i18n::t(i18n::MAC_INSIGHTS_CREATED), made, cx))
            .child(series_key(
                i18n::t(i18n::MAC_INSIGHTS_COMPLETED),
                closed,
                cx,
            ));
        let captions = table_head(
            0.,
            i18n::t(i18n::MAC_INSIGHTS_PERIOD),
            &[
                (i18n::t(i18n::MAC_INSIGHTS_CREATED).into(), FIGURE_W),
                (i18n::t(i18n::MAC_INSIGHTS_COMPLETED).into(), FIGURE_W),
            ],
            cx,
        );
        let mut head = vec![top, graph.into_any_element(), legend.into_any_element()];
        head.extend(notes(&trend).into_iter().map(|text| {
            div()
                .flex_none()
                .px(px(PAD))
                .pb(px(6.))
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(text)
                .into_any_element()
        }));
        head.push(captions);
        let rows = trend
            .periods
            .iter()
            .rev()
            .enumerate()
            .map(|(i, p)| {
                self.table_row_base(i, false, cx)
                    .child(div().flex_1().child(unit.label(p.start)))
                    .child(figure(p.created.to_string(), FIGURE_W, t.colors.text))
                    .child(figure(p.completed.to_string(), FIGURE_W, t.colors.text))
                    .into_any_element()
            })
            .collect();
        self.table_frame(head, rows, i18n::t(i18n::MAC_INSIGHTS_HINT_TREND), cx)
    }
}
