//! Painting what blocks show besides their text: section chevrons, images, link cards, table
//! grids and diagrams.
//! Owns: `TextInput::paint_art`, `paint_chart`.
use super::*;
use crate::i18n;
use model::flowchart::Shape;

/// Side of the square that resizes an image, at its lower right corner.
pub(super) const HANDLE: Pixels = px(12.);
/// Width of the menu mark at the right of a header cell.
pub(super) const CELL_MENU: Pixels = px(18.);

/// A line of text drawn with its left end (or its middle) at `at`.
#[allow(clippy::too_many_arguments)]
fn label(
    text: &str,
    at: Point<Pixels>,
    size: Pixels,
    height: Pixels,
    color: Hsla,
    centred: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let text: SharedString = text.replace('\n', " ").into();
    let run = TextRun {
        len: text.len(),
        font: window.text_style().font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(text, size, &[run], None);
    let x = if centred {
        at.x - shaped.width * 0.5
    } else {
        at.x
    };
    let _ = shaped.paint(
        point(x, at.y),
        height,
        gpui::TextAlign::Left,
        None,
        window,
        cx,
    );
}

fn boxed(bounds: Bounds<Pixels>, radius: Pixels, bg: Hsla, border: Hsla, window: &mut Window) {
    window.paint_quad(gpui::quad(
        bounds,
        radius,
        bg,
        px(1.),
        border,
        gpui::BorderStyle::default(),
    ));
}

/// Draw a diagram with its upper left corner at `origin`.
pub(super) fn paint_chart(
    art: &ChartArt,
    origin: Point<Pixels>,
    t: &Theme,
    window: &mut Window,
    cx: &mut App,
) {
    let (placed, scale) = match &art.drawing {
        Ok((p, s)) => (p, *s),
        Err(why) => {
            let why = i18n::fill(i18n::t(i18n::MAC_UI_DIAGRAM_ERROR), "why", why);
            let (size, lh) = (art.size, art.size * 1.5);
            let color = t.colors.danger;
            return label(&why, origin, size, lh, color, false, window, cx);
        }
    };
    let at = |x: f32, y: f32| point(origin.x + px(x * scale), origin.y + px(y * scale));
    let size = art.size * scale;
    let line = t.colors.text_quaternary;
    for e in &placed.edges {
        for s in e.points.windows(2) {
            let (a, b) = (at(s[0].0, s[0].1), at(s[1].0, s[1].1));
            let corner = point(a.x.min(b.x), a.y.min(b.y));
            let wide = (b.x - a.x).abs().max(px(1.));
            let high = (b.y - a.y).abs().max(px(1.));
            window.paint_quad(fill(Bounds::new(corner, gpui::size(wide, high)), line));
        }
        if e.arrow
            && let [.., from, to] = e.points[..]
        {
            // A head of narrowing slices towards the box it points at.
            let (dx, dy) = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
            let down = (to.0 - from.0).abs() < 0.5;
            let tip = at(to.0, to.1);
            for k in 1..5 {
                let back = k as f32 * 1.5;
                let half = px(k as f32);
                let slice = if down {
                    Bounds::new(
                        point(tip.x - half, tip.y - px(back * dy)),
                        gpui::size(half * 2. + px(1.), px(1.5)),
                    )
                } else {
                    Bounds::new(
                        point(tip.x - px(back * dx), tip.y - half),
                        gpui::size(px(1.5), half * 2. + px(1.)),
                    )
                };
                window.paint_quad(fill(slice, line));
            }
        }
    }
    for n in &placed.nodes {
        let b = Bounds::from_corners(at(n.x, n.y), at(n.x + n.w, n.y + n.h));
        let (radius, border) = match n.shape {
            Shape::Box => (t.radii.sm, t.colors.border_strong),
            Shape::Round => (b.size.height * 0.5, t.colors.border_strong),
            Shape::Choice => (px(0.), t.colors.accent),
        };
        boxed(b, radius, t.colors.raised, border, window);
        let middle = point(b.center().x, b.center().y - size * 0.75);
        let color = t.colors.text;
        label(&n.label, middle, size, size * 1.5, color, true, window, cx);
    }
    for e in &placed.edges {
        if e.label.is_empty() || e.points.len() < 2 {
            continue;
        }
        // On the stretch that reaches the target: above a level one, beside an upright one.
        let (a, b) = (e.points[e.points.len() - 2], e.points[e.points.len() - 1]);
        let middle = at((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
        let level = (a.1 - b.1).abs() < 0.5;
        let spot = if level {
            point(middle.x, middle.y - size * 1.45)
        } else {
            point(middle.x + px(6.), middle.y - size * 0.7)
        };
        let color = t.colors.text_secondary;
        label(&e.label, spot, size, size * 1.4, color, level, window, cx);
    }
}

impl TextInput {
    /// Paint what line `lb` shows besides its text.
    pub(in crate::input) fn paint_art(
        &self,
        lb: &LineBox,
        bounds: Bounds<Pixels>,
        t: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) {
        let at = |x: Pixels, y: Pixels| point(bounds.left() + x, bounds.top() + y);
        let wide = bounds.size.width;
        match &lb.art {
            Art::None => {}
            Art::Toggle { open, .. } => {
                let mark = if *open { "▾" } else { "▸" };
                let spot = at(px(4.), lb.y);
                let color = t.colors.text_secondary;
                label(mark, spot, lb.size, lb.lh, color, false, window, cx);
            }
            Art::Image {
                id, width, height, ..
            } => {
                let area = Bounds::new(
                    at(px(0.), lb.y - *height - px(4.)),
                    gpui::size(*width, *height),
                );
                let picture =
                    rich_image(cx, *id).and_then(|p| p.image.use_render_image(window, cx));
                match picture {
                    Some(data) => {
                        let _ = window.paint_image(
                            area,
                            area,
                            gpui::Corners::all(t.radii.md),
                            data,
                            0,
                            false,
                        );
                    }
                    None => boxed(
                        area,
                        t.radii.md,
                        t.colors.control,
                        t.colors.border_subtle,
                        window,
                    ),
                }
                let corner = point(area.right() - HANDLE, area.bottom() - HANDLE);
                boxed(
                    Bounds::new(corner, gpui::size(HANDLE, HANDLE)),
                    t.radii.sm,
                    t.colors.raised,
                    t.colors.border_strong,
                    window,
                );
            }
            Art::Card(card) => {
                let area =
                    Bounds::from_corners(at(px(0.), lb.y - px(5.)), at(wide, lb.bottom() - px(1.)));
                let clear = gpui::transparent_black();
                boxed(area, t.radii.md, clear, t.colors.border_subtle, window);
                let about = if card.title == card.site {
                    card.site.clone()
                } else {
                    format!("{} · {}", card.site, card.title)
                };
                let spot = at(lb.indent, lb.y + lb.text_h);
                let (size, color) = (lb.size * 0.88, t.colors.text_tertiary);
                label(&about, spot, size, lb.lh, color, false, window, cx);
            }
            Art::File { icon, size, .. } => {
                let area =
                    Bounds::from_corners(at(px(0.), lb.y - px(5.)), at(wide, lb.bottom() - px(1.)));
                let clear = gpui::transparent_black();
                boxed(area, t.radii.md, clear, t.colors.border_subtle, window);
                let side = px(18.);
                let top = area.center().y - side * 0.5;
                let glyph = Bounds::new(point(area.left() + px(12.), top), gpui::size(side, side));
                let _ = window.paint_svg(
                    glyph,
                    format!("icons/{icon}.svg").into(),
                    None,
                    gpui::TransformationMatrix::unit(),
                    t.colors.text_quaternary,
                    cx,
                );
                let spot = at(lb.indent, lb.y + lb.text_h);
                let (small, color) = (lb.size * 0.88, t.colors.text_tertiary);
                label(size, spot, small, lb.lh, color, false, window, cx);
            }
            Art::Row {
                header,
                columns,
                cell,
            } => {
                let line = t.colors.border_subtle;
                let (top, bottom) = (lb.top(), lb.bottom());
                let mut rule = |x: Pixels, y: Pixels, w: Pixels, h: Pixels| {
                    window.paint_quad(fill(Bounds::new(at(x, y), gpui::size(w, h)), line));
                };
                if *header {
                    rule(px(0.), top, wide, px(1.));
                }
                rule(px(0.), bottom - px(1.), wide, px(1.));
                for k in 0..=*columns {
                    let x = (*cell * k as f32).min(wide - px(1.));
                    rule(x, top, px(1.), bottom - top);
                }
                if *header {
                    for k in 0..*columns {
                        let spot = at(*cell * (k + 1) as f32 - CELL_MENU + px(4.), lb.y);
                        let color = t.colors.text_quaternary;
                        label("⌄", spot, lb.size, lb.lh, color, false, window, cx);
                    }
                }
            }
            Art::Chart(chart) => {
                let spot = at(px(CHART_PAD), lb.y + lb.text_h + px(6. + CHART_PAD));
                paint_chart(chart, spot, t, window, cx);
            }
        }
    }
}
