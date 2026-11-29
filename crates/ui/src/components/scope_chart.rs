//! Scope / started / completed burn-up chart and legend entry.
//! Props: `ChartSeries`, width, height.
//! States: rest; new data eases from the drawn lines over `base`.
//! Entry points: `scope_chart`, `legend`.
use super::diamond::pt;
use crate::motion;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{AnyElement, App, Hsla, PathBuilder, SharedString, canvas, div, px};

/// Series of the scope chart, one value per day from the first day of the range.
#[derive(Clone, Debug, Default)]
pub struct ChartSeries {
    pub scope: Vec<f32>,
    pub started: Vec<f32>,
    pub completed: Vec<f32>,
    /// Index of "today" (series longer than this are future days: not drawn).
    pub today: usize,
}

/// Scope / started / completed chart (burn-up; `w` is the maximum width, it shrinks to its parent): scope as a tertiary line, started in `warn`,
/// completed in `accent` with a 10 % area underneath; a vertical hairline marks today.
pub fn scope_chart(s: ChartSeries, w: f32, h: f32, cx: &App) -> impl IntoElement {
    let t = theme(cx);
    let (c_scope, c_started, c_done, grid, today_c) = (
        t.colors.text_tertiary,
        t.colors.warn,
        t.colors.accent,
        t.colors.border_subtle,
        t.colors.border_strong,
    );
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let (x0, y0) = (f32::from(b.origin.x), f32::from(b.origin.y));
            let mut s = s;
            let key = format!("{}-{}", x0 as i32, y0 as i32);
            for (name, series) in [
                ("scope", &mut s.scope),
                ("started", &mut s.started),
                ("completed", &mut s.completed),
            ] {
                *series = motion::canvas_tween_series(
                    window,
                    format!("chart-{name}-{key}"),
                    series,
                    motion::BASE,
                );
            }
            // Fill the laid-out width (`w` is only the upper bound) so narrow panels never overflow.
            let w = f32::from(b.size.width).min(w);
            let n = s.scope.len().max(2);
            let max = s
                .scope
                .iter()
                .chain(&s.started)
                .chain(&s.completed)
                .cloned()
                .fold(1.0_f32, f32::max);
            let sx = |i: usize| x0 + w * i as f32 / (n - 1) as f32;
            let sy = |v: f32| y0 + h - 2. - (h - 6.) * v / max;
            for k in 1..4 {
                let y = y0 + h * k as f32 / 4.;
                let mut g = PathBuilder::stroke(px(1.));
                g.move_to(pt(x0, y));
                g.line_to(pt(x0 + w, y));
                if let Ok(p) = g.build() {
                    window.paint_path(p, grid);
                }
            }
            let line =
                |v: &[f32], upto: usize, color: Hsla, width: f32, window: &mut gpui::Window| {
                    let upto = upto.min(v.len().saturating_sub(1));
                    if v.len() < 2 {
                        return;
                    }
                    let mut p = PathBuilder::stroke(px(width));
                    p.move_to(pt(sx(0), sy(v[0])));
                    for (i, val) in v.iter().enumerate().take(upto + 1).skip(1) {
                        p.line_to(pt(sx(i), sy(*val)));
                    }
                    if let Ok(p) = p.build() {
                        window.paint_path(p, color);
                    }
                };
            // completed area
            let cu = s.today.min(s.completed.len().saturating_sub(1));
            if s.completed.len() > 1 {
                let mut a = PathBuilder::fill();
                a.move_to(pt(sx(0), y0 + h - 2.));
                for (i, v) in s.completed.iter().enumerate().take(cu + 1) {
                    a.line_to(pt(sx(i), sy(*v)));
                }
                a.line_to(pt(sx(cu), y0 + h - 2.));
                a.close();
                if let Ok(p) = a.build() {
                    window.paint_path(p, c_done.opacity(0.10));
                }
            }
            line(&s.scope, usize::MAX, c_scope, 1.5, window);
            line(&s.started, s.today, c_started, 1.5, window);
            line(&s.completed, s.today, c_done, 1.5, window);
            let mut m = PathBuilder::stroke(px(1.));
            m.move_to(pt(sx(s.today), y0));
            m.line_to(pt(sx(s.today), y0 + h));
            if let Ok(p) = m.build() {
                window.paint_path(p, today_c);
            }
        },
    )
    .w_full()
    .max_w(px(w))
    .h(px(h))
    .flex_shrink_0()
}

/// Legend entry: coloured dot + label + value (12 px).
pub fn legend(label: impl Into<SharedString>, value: usize, color: Hsla, cx: &App) -> AnyElement {
    let t = theme(cx);
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(t.text.small)
        .text_color(t.colors.text_secondary)
        .child(div().size(px(8.)).rounded_full().bg(color))
        .child(label.into())
        .child(
            div()
                .font_weight(gpui::FontWeight(500.))
                .text_color(t.colors.text)
                .child(value.to_string()),
        )
        .into_any_element()
}
