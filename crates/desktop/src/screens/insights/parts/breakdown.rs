//! The breakdown: headline value, column chart (one column per value, stacked by segment) and
//! legend, above the table.
//!
//! Owns: `render_insights_breakdown`. At most `MAX_COLUMNS` columns are drawn; the rest fold
//! into one "Other" column (the table lists them all).
//! Depends on: `look`, `table`, `ui::column_chart`.
use super::look::Look;
use super::*;
use crate::data::insights::{Bucket, Key, Measure, Report};
use crate::i18n;
use ui::{Column, Mark, TipLine, column_chart, series_key};

/// Most columns drawn.
const MAX_COLUMNS: usize = 14;
/// Plot height (px).
const PLOT_H: f32 = 140.;

/// Columns a report is drawn with: every bucket, or the first ones plus "Other".
fn shown_columns(buckets: usize) -> usize {
    if buckets > MAX_COLUMNS {
        MAX_COLUMNS - 1
    } else {
        buckets
    }
}

/// The headline: a large value and what it counts.
pub(super) fn headline(value: String, caption: String, cx: &mut Context<Tracklet>) -> AnyElement {
    let t = theme(cx);
    div()
        .flex_none()
        .flex()
        .items_end()
        .flex_wrap()
        .gap(px(8.))
        .px(px(PAD))
        .pt(px(6.))
        .pb(px(6.))
        .child(
            div()
                .text_size(t.text.heading)
                .font_weight(FontWeight(600.))
                .text_color(t.colors.text)
                .child(value),
        )
        .child(
            div()
                .pb(px(3.))
                .text_size(t.text.small)
                .text_color(t.colors.text_tertiary)
                .child(caption),
        )
        .into_any_element()
}

fn summary(measure: Measure, r: &Report) -> (String, String) {
    let value = r.total.map_or("\u{2014}".into(), |v| measure.format(v));
    let missing = r.issues - r.samples;
    let caption = match measure {
        Measure::Count if r.issues == 1 => i18n::t(i18n::MAC_INSIGHTS_ISSUE_UNIT).into(),
        Measure::Count => i18n::t(i18n::MAC_INSIGHTS_ISSUES_UNIT).into(),
        Measure::Estimate if missing == 0 => i18n::t(i18n::MAC_INSIGHTS_POINTS_UNIT).into(),
        Measure::Estimate => {
            i18n::fill(i18n::t(i18n::MAC_INSIGHTS_POINTS_MISSING), "count", missing)
        }
        _ if r.samples == 0 => i18n::t(i18n::MAC_INSIGHTS_NO_DATES).into(),
        m => {
            let text = i18n::fill(
                i18n::t(i18n::MAC_INSIGHTS_MEDIAN_OF),
                "measure",
                m.name().to_lowercase(),
            );
            let text = i18n::fill(&text, "count", r.samples);
            i18n::fill(&text, "total", r.issues)
        }
    };
    (value, caption)
}

impl Tracklet {
    pub(super) fn render_insights_breakdown(
        &mut self,
        d: &Derived,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let segment = d.config.effective_segment();
        let slots = segment
            .map(|s| self.insights.colours.assign(s, &d.report.segments))
            .unwrap_or_default();
        let look = Look::new(segment.unwrap_or(d.config.slice), slots, cx);
        let (value, caption) = summary(d.config.measure, &d.report);
        let top = headline(value, caption, cx);
        let chart = self.render_insights_chart(d, &look, width, cx);
        let legend = segment.map(|seg| {
            let mut row = div()
                .flex_none()
                .flex()
                .flex_wrap()
                .gap_x(px(12.))
                .gap_y(px(4.))
                .px(px(PAD))
                .pb(px(8.));
            let mut other = false;
            for k in &d.report.segments {
                match look.color(*k) {
                    Some(c) => {
                        row = row.child(series_key(k.label(seg, &self.lookup), c, cx));
                    }
                    None => other = true,
                }
            }
            if other {
                row = row.child(series_key(
                    i18n::t(i18n::MAC_INSIGHTS_OTHER),
                    look.other(),
                    cx,
                ));
            }
            row.into_any_element()
        });
        let mut head = vec![top, chart];
        head.extend(legend);
        self.render_insights_table(d, &look, head, cx)
    }

    fn render_insights_chart(
        &mut self,
        d: &Derived,
        look: &Look,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let report = &d.report;
        let (measure, slice) = (d.config.measure, d.config.slice);
        let segment = d.config.effective_segment();
        let shown = shown_columns(report.buckets.len());
        // What each mark of each column stands for (`None`: the folded "Other" mark).
        let mut marked: Vec<Vec<Option<Key>>> = vec![];
        let mut columns = vec![];
        let primary = theme(cx).chart().primary;
        let mut groups: Vec<Vec<&Bucket>> =
            report.buckets[..shown].iter().map(|b| vec![b]).collect();
        if shown < report.buckets.len() {
            groups.push(report.buckets[shown..].iter().collect());
        }
        let crowded = (width - 66.) / (groups.len().max(1) as f32) < 18.;
        for (i, group) in groups.iter().enumerate() {
            let folded = i >= shown;
            let first = group[0];
            let title = if folded {
                i18n::fill(
                    i18n::t(i18n::MAC_INSIGHTS_FOLDED_MORE),
                    "count",
                    group.len(),
                )
            } else {
                first.key.label(slice, &self.lookup)
            };
            // Medians do not add up: the folded column of a duration shows no height.
            let total: Option<f64> = if measure.is_duration() {
                first.value.filter(|_| !folded)
            } else {
                Some(group.iter().filter_map(|b| b.value).sum())
            };
            let issues: usize = group.iter().map(|b| b.issues).sum();
            let samples: usize = group.iter().map(|b| b.samples).sum();
            let mut tip = vec![];
            let line = |label: &str, value: String| TipLine {
                color: None,
                label: label.to_string().into(),
                value: value.into(),
            };
            if measure != Measure::Count {
                tip.push(line(
                    measure.name(),
                    total.map_or("\u{2014}".into(), |v| measure.format(v)),
                ));
            }
            tip.push(line(i18n::t(i18n::MAC_INSIGHTS_ISSUES), issues.to_string()));
            if measure.is_duration() && !folded {
                tip.push(line(
                    i18n::t(i18n::MAC_INSIGHTS_WITH_DATES),
                    samples.to_string(),
                ));
            }
            let (mut marks, mut keys) = (vec![], vec![]);
            if let Some(seg) = segment {
                let mut other = 0.;
                for k in &report.segments {
                    let v: f64 = group
                        .iter()
                        .flat_map(|b| &b.parts)
                        .filter(|p| p.key == *k)
                        .map(|p| p.value)
                        .sum();
                    let Some(color) = look.color(*k) else {
                        other += v;
                        continue;
                    };
                    marks.push(Mark {
                        value: v as f32,
                        color,
                    });
                    keys.push(Some(*k));
                    if v > 0. {
                        tip.push(TipLine {
                            color: Some(color),
                            label: k.label(seg, &self.lookup).into(),
                            value: measure.format(v).into(),
                        });
                    }
                }
                if other > 0. {
                    marks.push(Mark {
                        value: other as f32,
                        color: look.other(),
                    });
                    keys.push(None);
                    tip.push(TipLine {
                        color: Some(look.other()),
                        label: i18n::t(i18n::MAC_INSIGHTS_OTHER).into(),
                        value: measure.format(other).into(),
                    });
                }
            } else {
                marks.push(Mark {
                    value: total.unwrap_or(0.) as f32,
                    color: if folded { look.other() } else { primary },
                });
            }
            marked.push(keys);
            let glyph = (!crowded).then(|| {
                if folded {
                    icon("ellipsis", 14., theme(cx).colors.text_tertiary).into_any_element()
                } else {
                    self.insights_glyph(slice, first.key, cx)
                }
            });
            columns.push(Column {
                key: if folded {
                    "other".into()
                } else {
                    format!("{:?}", first.key).into()
                },
                marks,
                title: title.into(),
                tip,
                glyph,
                selected: !folded && self.insights_selected(slice, first.key),
            });
        }
        let cursor = self.insights.cursor.and_then(|at| {
            lines(report, self.insights.expanded)
                .get(at)
                .map(|l| l.bucket.min(columns.len().saturating_sub(1)))
        });
        let (this, derived) = (cx.entity(), d.clone());
        let chart = column_chart("insights-chart", columns)
            .height(PLOT_H)
            .cursor(cursor)
            .format(move |v| measure.format(v as f64))
            .on_pick(move |column, mark, window, cx| {
                if column >= shown {
                    return;
                }
                let key = mark.and_then(|m| marked[column].get(m).copied().flatten());
                this.update(cx, |t, cx| {
                    // A segment picks both properties; the folded mark only the column.
                    let part = key.and_then(|k| {
                        derived.report.buckets[column]
                            .parts
                            .iter()
                            .position(|p| p.key == k)
                    });
                    let line = Line {
                        bucket: column,
                        part,
                    };
                    window.focus(&t.focus, cx);
                    t.insights_pick(&derived, line, cx);
                });
            });
        div()
            .flex_none()
            .w_full()
            .px(px(PAD))
            .pb(px(4.))
            .child(chart)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_breakdowns_fold_their_tail() {
        assert_eq!(shown_columns(5), 5);
        assert_eq!(shown_columns(MAX_COLUMNS), MAX_COLUMNS);
        assert_eq!(shown_columns(40), MAX_COLUMNS - 1);
    }

    #[test]
    fn the_headline_says_what_is_missing() {
        let r = Report {
            total: Some(12.),
            issues: 8,
            samples: 5,
            ..Default::default()
        };
        assert_eq!(
            summary(Measure::Estimate, &r).1,
            "points \u{b7} 3 without an estimate"
        );
        assert_eq!(
            summary(Measure::LeadTime, &r),
            (
                "12 d".into(),
                "median lead time \u{b7} 5 of 8 issues".into()
            )
        );
        let none = Report {
            issues: 3,
            ..Default::default()
        };
        assert_eq!(summary(Measure::CycleTime, &none).0, "\u{2014}");
    }
}
