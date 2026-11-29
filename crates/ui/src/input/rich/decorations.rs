//! Rich-text per-line decorations: inline runs from marks, selection rectangles, block decorations
//! (bullets, checkboxes, quote bars, code blocks, dividers) and line heights. Entry point: `paint_decorations`.
use super::*;

impl TextInput {
    pub(in crate::input) fn line_runs(
        &self,
        t: &Theme,
        range: Range<usize>,
        base: &Font,
        color: Hsla,
        weight: f32,
        mono: bool,
    ) -> Vec<TextRun> {
        let mut cuts = vec![range.start, range.end];
        let clip = |r: &Range<usize>| r.start.max(range.start)..r.end.min(range.end);
        for r in &self.runs {
            let c = clip(&r.range);
            if c.start < c.end {
                cuts.push(c.start);
                cuts.push(c.end);
            }
        }
        let marked = self.marked_range.clone().map(|m| clip(&m));
        if let Some(m) = &marked {
            cuts.push(m.start);
            cuts.push(m.end);
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = vec![];
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if a >= b {
                continue;
            }
            let attrs = self
                .runs
                .iter()
                .find(|r| r.range.start <= a && a < r.range.end)
                .map(|r| r.attrs.clone())
                .unwrap_or_default();
            let linkish = attrs.link.is_some() || attrs.mention.is_some();
            let in_marked = marked.as_ref().is_some_and(|m| m.start <= a && b <= m.end);
            let col = if linkish { t.colors.text_link } else { color };
            out.push(TextRun {
                len: b - a,
                font: font_for(base, &attrs, weight, mono),
                color: col,
                background_color: if attrs.mention.is_some() {
                    Some(t.colors.accent_soft)
                } else if attrs.code && !mono {
                    Some(t.colors.control)
                } else {
                    None
                },
                underline: (attrs.link.is_some() || in_marked).then(|| UnderlineStyle {
                    color: Some(col),
                    thickness: px(1.),
                    wavy: false,
                }),
                strikethrough: attrs.strike.then(|| StrikethroughStyle {
                    thickness: px(1.),
                    color: Some(col),
                }),
            });
        }
        out
    }

    pub(in crate::input) fn selection_rects(
        &self,
        sel: &Range<usize>,
        width: Pixels,
    ) -> Vec<Bounds<Pixels>> {
        let lines = self.lines.borrow();
        let mut out = vec![];
        for lb in lines.iter().filter(|l| !l.hidden) {
            let (s, e) = (lb.start, lb.end());
            if sel.end < s || sel.start > e + 1 || (sel.start == sel.end) {
                continue;
            }
            let a = sel.start.max(s) - s;
            let b = sel.end.min(e).saturating_sub(s);
            let through = sel.end > e; // the newline is selected too
            out.extend(lb.selection(a, b, through, width));
        }
        out
    }

    /// Paint block decorations behind/next to the text.
    pub(in crate::input) fn paint_decorations(
        &self,
        bounds: Bounds<Pixels>,
        t: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) {
        let lines = self.lines.borrow();
        let mut i = 0;
        while i < lines.len() {
            let lb = &lines[i];
            if lb.hidden {
                i += 1;
                continue;
            }
            match lb.block {
                Block::Code | Block::Diagram => {
                    let mut j = i;
                    while j + 1 < lines.len() && lines[j + 1].block == lb.block {
                        j += 1;
                    }
                    let last = &lines[j];
                    let top = bounds.top() + lb.y - px(4.);
                    let bot = bounds.top() + last.y + last.height() + px(4.);
                    window.paint_quad(gpui::quad(
                        Bounds::from_corners(point(bounds.left(), top), point(bounds.right(), bot)),
                        t.radii.md,
                        t.colors.control,
                        px(0.),
                        t.colors.border_subtle,
                        gpui::BorderStyle::default(),
                    ));
                    i = j;
                    self.paint_art(&lines[j], bounds, t, window, cx);
                }
                Block::Detail => {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.left() + px(7.), bounds.top() + lb.y),
                            size(px(1.), lb.height()),
                        ),
                        t.colors.border_subtle,
                    ));
                }
                Block::Quote => {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.left(), bounds.top() + lb.y),
                            size(px(2.), lb.height()),
                        ),
                        t.colors.border_strong,
                    ));
                }
                Block::Divider => {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.left(), bounds.top() + lb.y + lb.lh * 0.5),
                            size(bounds.size.width, px(1.)),
                        ),
                        t.colors.border_strong,
                    ));
                }
                Block::Bullet | Block::Numbered => {
                    let (txt, col) = if lb.block == Block::Bullet {
                        ("•".to_string(), t.colors.text_secondary)
                    } else {
                        (format!("{}.", lb.ordinal), t.colors.text_secondary)
                    };
                    let style = window.text_style();
                    let run = TextRun {
                        len: txt.len(),
                        font: style.font(),
                        color: col,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped = window
                        .text_system()
                        .shape_line(txt.into(), lb.size, &[run], None);
                    let x = (lb.indent - px(6.) - shaped.width).max(px(0.));
                    let _ = shaped.paint(
                        point(bounds.left() + x, bounds.top() + lb.y),
                        lb.lh,
                        gpui::TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                Block::Todo | Block::Done => {
                    let s = px(14.);
                    let b = Bounds::new(
                        point(
                            bounds.left() + px(1.),
                            bounds.top() + lb.y + (lb.lh - s) * 0.5,
                        ),
                        size(s, s),
                    );
                    let done = lb.block == Block::Done;
                    window.paint_quad(gpui::quad(
                        b,
                        t.radii.sm,
                        if done {
                            t.colors.accent
                        } else {
                            t.colors.window
                        },
                        px(1.),
                        if done {
                            t.colors.accent
                        } else {
                            t.colors.border_strong
                        },
                        gpui::BorderStyle::default(),
                    ));
                    if done {
                        let style = window.text_style();
                        let run = TextRun {
                            len: "✓".len(),
                            font: style.font(),
                            color: t.colors.accent_fg,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let sh = window
                            .text_system()
                            .shape_line("✓".into(), px(11.), &[run], None);
                        let _ = sh.paint(
                            point(b.left() + (s - sh.width) * 0.5, b.top() + px(0.5)),
                            px(13.),
                            gpui::TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
                _ => self.paint_art(lb, bounds, t, window, cx),
            }
            i += 1;
        }
    }

    pub(in crate::input) fn line_height_at(&self, off: usize) -> Pixels {
        let lines = self.lines.borrow();
        lines
            .iter()
            .find(|l| off >= l.start && off <= l.end())
            .map(|l| l.lh)
            .unwrap_or(self.line_height)
    }
}
