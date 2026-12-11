//! Projects timeline mode: zoom scale, pan / scroll and the roadmap bars.
//! Owns: `Zoom` scale methods, `render_projects_timeline`, `solid_avatar`.
//! Depends on: `state::Zoom`, `rows`, `timeline_deps`.
use super::timeline_deps::{Bar, dependency_lines};
use super::*;
use crate::i18n;

/// Width of the fixed property columns over the left of the timeline, in px.
const LEFT_W: f32 = 330.;
/// Space between those columns and a label pinned next to them.
const LABEL_PAD: f32 = 8.;
/// Narrowest width a bar's name and summary are given.
const LABEL_MIN_W: f32 = 320.;

impl Zoom {
    /// Display label.
    pub(super) fn label(self) -> &'static str {
        match self {
            Zoom::Week => i18n::t(i18n::MAC_PROJECTS_WEEK),
            Zoom::Month => i18n::t(i18n::MAC_PROJECTS_MONTH),
            Zoom::Quarter => i18n::t(i18n::MAC_PROJECTS_QUARTER),
            Zoom::Year => i18n::t(i18n::MAC_PROJECTS_YEAR),
        }
    }
    /// Keyboard hint.
    pub(super) fn key(self) -> &'static str {
        match self {
            Zoom::Week => "W",
            Zoom::Month => "M",
            Zoom::Quarter => "Q",
            Zoom::Year => "Y",
        }
    }
    /// Logical px per day.
    pub(super) fn ppd(self) -> f32 {
        match self {
            Zoom::Week => 36.,
            Zoom::Month => 15.,
            Zoom::Quarter => 6.,
            Zoom::Year => 2.5,
        }
    }
    /// x of "today" inside the timeline area at scroll offset 0.
    fn today_x(self) -> f32 {
        match self {
            Zoom::Year => 665.,
            Zoom::Quarter => 520.,
            Zoom::Month => 380.,
            Zoom::Week => 300.,
        }
    }
    /// Distance between day-number ticks, in days.
    fn tick_days(self) -> i64 {
        match self {
            Zoom::Year => 14,
            Zoom::Quarter => 7,
            Zoom::Month => 7,
            Zoom::Week => 1,
        }
    }
}

/// Day numbers closer to today than this (px, centre to centre) would run into the today pill.
const TODAY_CLEAR: f32 = 32.;

impl Tracklet {
    // ------------------------------------------------------------------ timeline mode
    /// Timeline mode: property columns plus the roadmap bars.
    pub(super) fn render_projects_timeline(
        &mut self,
        mut rows: Vec<PRow>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx);
        let z = self.proj.zoom;
        let ppd = z.ppd();
        let td = today();
        let base_x = z.today_x() - self.proj.pan;
        let xo = move |day: i64| base_x + (day - td) as f32 * ppd;
        if self.proj.order_by == ProjOrder::Name {
            rows.sort_by_key(|r| r.start.unwrap_or(i64::MAX));
        }
        let mut bars = std::collections::HashMap::new();
        // Visible day range (the panel clips what is out of view).
        let (d0, d1) = (
            td + ((-base_x - 40.) / ppd).floor() as i64,
            td + ((1500. - base_x) / ppd).ceil() as i64,
        );
        let mut layers: Vec<AnyElement> = vec![];
        // weekend bands (zoomed in only)
        if matches!(z, Zoom::Month | Zoom::Week) {
            for d in d0..=d1 {
                // Epoch day 0 is a Thursday: Saturday = (d + 4) % 7 == 5.
                if (d + 4).rem_euclid(7) == 5 {
                    layers.push(
                        div()
                            .absolute()
                            .top(px(0.))
                            .bottom(px(0.))
                            .left(px(xo(d)))
                            .w(px(2. * ppd))
                            .bg(t.colors.row_hover)
                            .into_any_element(),
                    );
                }
            }
        }
        // axis header
        let mut axis: Vec<AnyElement> = vec![];
        for d in d0..=d1 {
            let (y, m, day) = civil_from_days(d);
            if day == 1 {
                let name = [
                    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV",
                    "DEC",
                ][(m - 1) as usize];
                axis.push(
                    div()
                        .absolute()
                        .top(px(8.))
                        .left(px(xo(d)))
                        .whitespace_nowrap()
                        .text_size(t.text.micro)
                        .font_weight(FontWeight(450.))
                        .text_color(t.colors.text_secondary)
                        .child(if m == 1 {
                            format!("{name} {y}")
                        } else {
                            name.to_string()
                        })
                        .into_any_element(),
                );
            }
            let tick = if z.tick_days() == 14 {
                (d - 20_276).rem_euclid(14) == 0
            } else if z.tick_days() == 7 {
                (d + 3).rem_euclid(7) == 0
            } else {
                true
            };
            if tick && (d - td).abs() as f32 * ppd > TODAY_CLEAR && !(m == 1 && day < 6) {
                axis.push(
                    div()
                        .absolute()
                        .top(px(24.))
                        .left(px(xo(d) - 12.))
                        .w(px(24.))
                        .flex()
                        .justify_center()
                        .text_size(t.text.micro)
                        .text_color(t.colors.text_meta)
                        .child(day.to_string())
                        .into_any_element(),
                );
            }
        }
        let tx = xo(td);
        let (_, tm, tdn) = civil_from_days(td);
        let mname = [
            "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
        ][(tm - 1) as usize];
        let today_pill = div()
            .absolute()
            .top(px(23.))
            .left(px(tx - 22.))
            .h(px(15.))
            .px(px(4.))
            .flex()
            .items_center()
            .rounded(px(3.))
            .bg(t.colors.accent.opacity(0.55))
            .text_size(t.text.micro)
            .font_weight(FontWeight(500.))
            .text_color(t.colors.accent_fg)
            .child(format!("{mname} {tdn}"));
        let header = div()
            .relative()
            .when(ui::probes_enabled(), |d| {
                d.child(ui::probe("timeline".into()))
            })
            .h(px(42.))
            .flex_none()
            .overflow_hidden()
            .border_t_1()
            .border_b_1()
            .border_color(t.colors.border_subtle)
            .children(axis)
            .child(today_pill);
        // rows
        let mut body: Vec<AnyElement> = vec![];
        let mut left: Vec<AnyElement> = vec![];
        for (i, r) in rows.iter().enumerate() {
            let cy = 13. + 72. * i as f32 + 36.;
            let pid = r.id;
            // left sticky column
            left.push(
                div()
                    .id(("tl-row", i))
                    .pressable(r.name.clone())
                    .absolute()
                    .left(px(0.))
                    .top(px(cy - 36.))
                    .w(px(LEFT_W))
                    .h(px(72.))
                    .pl(px(22.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover_bg(t.colors.row_hover, t.radii.md)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_project(pid, window, cx)
                    }))
                    .child(self.project_glyph(r.icon, r.color, 16.))
                    .child(
                        div()
                            .ml(px(10.))
                            .w(px(135.))
                            .flex_none()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.body)
                            .font_weight(FontWeight(500.))
                            .text_color(t.colors.text)
                            .child(r.name.clone()),
                    )
                    .child(div().w(px(18.4)).child(match r.health {
                        Some(h) => health_glyph(h, 13., cx).ml(px(2.)).into_any_element(),
                        None => div().into_any_element(),
                    }))
                    .child(div().ml(px(19.)).w(px(16.)).child(status_icon(
                        pstatus(r.state).1,
                        t.status_color(pstatus(r.state).1),
                        14.,
                    )))
                    .child(
                        div()
                            .ml(px(19.))
                            .w(px(16.))
                            .child(priority_icon(r.priority, cx)),
                    )
                    .child(
                        div().ml(px(15.)).w(px(20.)).child(match &r.lead {
                            Some((_, n)) => {
                                solid_avatar(n, 16., t.colors.accent_fg).into_any_element()
                            }
                            None => icon("circle-user-round", 16., t.colors.text_quaternary)
                                .into_any_element(),
                        }),
                    )
                    .into_any_element(),
            );
            // bar
            let (Some(s0), Some(e0)) = (r.start, r.target) else {
                continue;
            };
            let (s, e) = match self.proj.tl_drag {
                Some(d) if d.id == pid => d.dates(ppd, z.snaps_to_week()),
                _ => (s0, e0),
            };
            let (x0, x1) = (xo(s), xo(e));
            let w = (x1 - x0).max(22.);
            bars.insert(
                pid,
                Bar {
                    y: cy,
                    x0,
                    x1: x0 + w,
                    start: s,
                    end: e,
                },
            );
            let sub = if r.summary.is_empty() {
                String::new()
            } else {
                r.summary.clone()
            };
            body.push(
                div()
                    .id(("tl-bar", i))
                    .absolute()
                    .left(px(x0))
                    .top(px(cy - 12.))
                    .w(px(w))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(5.))
                    .rounded(px(7.))
                    .bg(t.colors.raised)
                    .border_1()
                    .border_color(t.colors.border_subtle)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            this.begin_tl_drag(
                                pid,
                                DragMode::Move,
                                f32::from(ev.position.x),
                                s0,
                                e0,
                                cx,
                            )
                        }),
                    )
                    .child(
                        div()
                            .id(("tl-h0", i))
                            .absolute()
                            .left(px(0.))
                            .top(px(0.))
                            .bottom(px(0.))
                            .w(px(6.))
                            .cursor_ew_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.begin_tl_drag(
                                        pid,
                                        DragMode::ResizeStart,
                                        f32::from(ev.position.x),
                                        s0,
                                        e0,
                                        cx,
                                    )
                                }),
                            ),
                    )
                    .child(
                        div()
                            .id(("tl-h1", i))
                            .absolute()
                            .right(px(0.))
                            .top(px(0.))
                            .bottom(px(0.))
                            .w(px(6.))
                            .cursor_ew_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.begin_tl_drag(
                                        pid,
                                        DragMode::ResizeEnd,
                                        f32::from(ev.position.x),
                                        s0,
                                        e0,
                                        cx,
                                    )
                                }),
                            ),
                    )
                    .child(diamond(
                        12.,
                        (r.state == 1).then_some(t.colors.warn),
                        if r.state == 1 {
                            t.colors.warn
                        } else {
                            t.colors.text_tertiary
                        },
                    ))
                    .child(diamond(
                        12.,
                        (r.done == r.total && r.total > 0).then_some(t.colors.text_tertiary),
                        t.colors.text_tertiary,
                    ))
                    .into_any_element(),
            );
            // Name and summary stay readable when the bar starts under the left columns.
            // A bar entirely under those columns shows no label at all.
            let labelled = x0 + w > LEFT_W + LABEL_PAD;
            let label_x = x0.max(LEFT_W + LABEL_PAD);
            let label_w = (x0 + w - label_x).max(LABEL_MIN_W);
            if labelled {
                body.push(
                    div()
                        .absolute()
                        .left(px(label_x))
                        .top(px(cy - 36.))
                        .h(px(18.))
                        .w(px(label_w))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.body)
                        .font_weight(FontWeight(500.))
                        .text_color(t.colors.text)
                        .child(r.name.clone())
                        .into_any_element(),
                );
            }
            if labelled && !sub.is_empty() && w > 40. {
                body.push(
                    div()
                        .absolute()
                        .left(px(label_x))
                        .top(px(cy + 16.))
                        .w(px(label_w))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.small)
                        .text_color(t.colors.text_quaternary)
                        .child(sub)
                        .into_any_element(),
                );
            }
        }
        // today line
        let today_line = div()
            .absolute()
            .top(px(0.))
            .bottom(px(0.))
            .left(px(tx))
            .w(px(1.))
            .bg(t.colors.accent.opacity(0.55));
        // scrollbar thumb (position follows the pan)
        let thumb_w = 366.;
        let thumb_x = (416. + self.proj.pan * 0.1).clamp(8., 600.);
        let scrollbar = div()
            .absolute()
            .bottom(px(5.))
            .left(px(thumb_x))
            .w(px(thumb_w))
            .h(px(5.))
            .rounded_full()
            .bg(t.colors.text_quaternary.opacity(0.7));
        div()
            .id("timeline")
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if let Some(d) = &mut this.proj.tl_drag {
                    d.dx = f32::from(ev.position.x) - d.x0;
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, cx| this.finish_tl_drag(window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, cx| this.finish_tl_drag(window, cx)),
            )
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                let d = ev.delta.pixel_delta(px(16.));
                this.proj.pan += f32::from(-d.x) + f32::from(-d.y) * 0.0;
                cx.notify();
            }))
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .overflow_hidden()
                    .children(layers)
                    .child(today_line)
                    // Under the bars, so a line never covers the bar it leads to.
                    .children(dependency_lines(&rows, &bars, cx))
                    .children(body)
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(0.))
                            .w(px(LEFT_W))
                            .h_full()
                            .bg(t.colors.canvas),
                    )
                    .children(left)
                    .child(scrollbar),
            )
            .into_any_element()
    }
}

/// Opaque initial avatar (timeline property column).
fn solid_avatar(name: &str, size: f32, fg: Hsla) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(avatar_color(name))
        .text_size(px(9.))
        .font_weight(FontWeight(600.))
        .text_color(fg)
        .child(
            name.chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default(),
        )
}
