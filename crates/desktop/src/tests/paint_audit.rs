//! Generic layout detector over the painted scene: reads the glyphs and fills of a rendered frame
//! and reports text painted over other text, text cut by its clip box sideways, and text that spills
//! out of the box drawn under it. Needs no instrumentation of the screens.
//!
//! Owns: `Ink`, `Fill`, `audit` (pure), `audit_window` (reads a window's scene).
//! Entry points: `audit_window`, used by `layout_tests`.
//! Not allowed: knowing about screens.
// Its caller, the sweep, needs the macOS text system.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]
use gpui::{Bounds, Pixels, ScaledPixels, Window};

/// An axis-aligned rectangle in logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct R {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl R {
    fn cross(self, o: R) -> R {
        R {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
    /// The smallest rectangle holding both (an empty one holds nothing).
    fn around(self, o: R) -> R {
        let empty = |r: R| r.x1 <= r.x0 || r.y1 <= r.y0;
        if empty(o) {
            return self;
        }
        if empty(self) {
            return o;
        }
        R {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    fn w(self) -> f32 {
        self.x1 - self.x0
    }
    fn h(self) -> f32 {
        self.y1 - self.y0
    }
    fn covers(self, o: R) -> bool {
        self.x0 <= o.x0 + 0.5
            && self.y0 <= o.y0 + 0.5
            && self.x1 >= o.x1 - 0.5
            && self.y1 >= o.y1 - 0.5
    }
}

/// One painted glyph: its full box, the clip it is painted under and its draw order.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ink {
    pub full: R,
    pub clip: R,
    pub order: u32,
}

/// One painted quad: visible box, draw order, fill opacity and whether it draws a border.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fill {
    pub rect: R,
    pub order: u32,
    pub alpha: f32,
    pub border: bool,
}

/// Overlap two glyph boxes may share: neighbours of one run touch (kerning, antialiasing) by up to
/// this many px, or this part of the narrower glyph.
const TOUCH_X: f32 = 3.0;
const TOUCH_PART: f32 = 0.45;
const TOUCH_Y: f32 = 3.0;
/// How far a glyph may poke out of a box or clip before it counts.
const SPILL: f32 = 2.0;
/// How close to a sideways scroller's edge a cut glyph counts as scrolled out.
const EDGE: f32 = 12.;
/// Opacity from which a fill hides what is under it.
const OPAQUE: f32 = 0.9;

fn hidden(fills: &[Fill], lower: u32, upper: u32, area: R) -> bool {
    fills
        .iter()
        .any(|f| f.alpha >= OPAQUE && f.order > lower && f.order <= upper && f.rect.covers(area))
}

/// Defect lines for one frame, merged per text row.
/// `scrollers` are horizontally scrolling areas, where content may be cut at their left and right.
pub(super) fn audit(ink: &[Ink], fills: &[Fill], scrollers: &[R]) -> Vec<String> {
    let mut found: Vec<(&'static str, R)> = vec![];
    let mut seen: Vec<(R, Ink)> = ink
        .iter()
        .map(|g| (g.full.cross(g.clip), *g))
        .filter(|(v, _)| v.w() > 0.5 && v.h() > 0.5)
        .collect();
    seen.sort_by(|a, b| a.0.x0.total_cmp(&b.0.x0));
    for (i, (a, ga)) in seen.iter().enumerate() {
        for (b, gb) in seen[i + 1..].iter().take_while(|(b, _)| b.x0 < a.x1) {
            let c = a.cross(*b);
            if c.w() > TOUCH_X.max(TOUCH_PART * a.w().min(b.w())) && c.h() > TOUCH_Y {
                let (lo, hi) = (ga.order.min(gb.order), ga.order.max(gb.order));
                if !hidden(fills, lo, hi, c) {
                    found.push(("text over text", c));
                }
            }
        }
        // Cut sideways by the clip box: truncation must end in an ellipsis instead.
        let scrolled = scrollers.iter().any(|s| {
            a.y0 >= s.y0 - SPILL
                && a.y1 <= s.y1 + SPILL
                && (a.x0 - s.x0).abs().min((a.x1 - s.x1).abs()) < EDGE
        });
        if (ga.clip.x0 - ga.full.x0 > SPILL || ga.full.x1 - ga.clip.x1 > SPILL)
            && !scrolled
            && !hidden(fills, ga.order, u32::MAX, *a)
        {
            found.push(("text cut sideways", *a));
        }
        // The smallest box drawn under the glyph that holds its centre.
        let (cx, cy) = ((a.x0 + a.x1) / 2., (a.y0 + a.y1) / 2.);
        // `fills` are in paint order: a later opaque one over the glyph hides an earlier box
        // (quads that only overlap each other share a draw order).
        let covered = |i: usize| {
            fills[i + 1..]
                .iter()
                .any(|c| c.alpha >= OPAQUE && c.order <= ga.order && c.rect.covers(*a))
        };
        let under = fills
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                f.order <= ga.order
                    && (f.alpha > 0.04 || f.border)
                    && f.rect.w() >= 10.
                    && f.rect.h() >= 10.
                    && f.rect.x0 <= cx
                    && cx <= f.rect.x1
                    && f.rect.y0 <= cy
                    && cy <= f.rect.y1
                    // Boxes of the page under a popover or a panel are not the text's box.
                    && !covered(*i)
            })
            .map(|(_, f)| f)
            .min_by(|p, q| (p.rect.w() * p.rect.h()).total_cmp(&(q.rect.w() * q.rect.h())));
        // A glyph scrolled partly out of its list is cut together with its row's highlight.
        let scrolled_away = ga.clip.y0 - ga.full.y0 > 0.5 || ga.full.y1 - ga.clip.y1 > 0.5;
        if let Some(f) = under.filter(|_| !scrolled_away && !scrolled) {
            let r = f.rect;
            if (r.x0 - a.x0 > SPILL
                || a.x1 - r.x1 > SPILL
                || r.y0 - a.y0 > SPILL
                || a.y1 - r.y1 > SPILL)
                && !hidden(fills, ga.order, u32::MAX, *a)
            {
                found.push(("text spills out of its box", *a));
            }
        }
    }
    merge(found)
}

/// One line per kind and text row: `kind x a..b y c (n glyphs)`.
fn merge(mut found: Vec<(&'static str, R)>) -> Vec<String> {
    found.sort_by(|a, b| {
        (a.0, (a.1.y0 / 8.) as i32)
            .cmp(&(b.0, (b.1.y0 / 8.) as i32))
            .then(a.1.x0.total_cmp(&b.1.x0))
    });
    let mut rows: Vec<(&'static str, R, usize)> = vec![];
    for (kind, r) in found {
        match rows.last_mut() {
            Some((k, m, n)) if *k == kind && (m.y0 - r.y0).abs() < 12. && r.x0 - m.x1 < 40. => {
                m.x1 = m.x1.max(r.x1);
                m.y1 = m.y1.max(r.y1);
                *n += 1;
            }
            _ => rows.push((kind, r, 1)),
        }
    }
    rows.into_iter()
        .map(|(k, r, n)| {
            format!(
                "{k} at x {:.0}..{:.0} y {:.0}..{:.0} ({n} glyphs)",
                r.x0, r.x1, r.y0, r.y1
            )
        })
        .collect()
}

/// Audit the last rendered frame of `window`; also returns how many glyphs it painted.
pub(super) fn audit_window(window: &Window, scrollers: &[Bounds<Pixels>]) -> (usize, Vec<String>) {
    let scale = window.scale_factor();
    let rect = |b: Bounds<ScaledPixels>| {
        let v = |p: ScaledPixels| p.as_f32() / scale;
        R {
            x0: v(b.origin.x),
            y0: v(b.origin.y),
            x1: v(b.origin.x) + v(b.size.width),
            y1: v(b.origin.y) + v(b.size.height),
        }
    };
    let scene = window.rendered_scene();
    let mut ink: Vec<Ink> = scene
        .monochrome_sprites
        .iter()
        .map(|s| Ink {
            full: rect(s.bounds),
            clip: rect(s.content_mask.bounds),
            order: s.order,
        })
        .collect();
    ink.extend(scene.subpixel_sprites.iter().map(|s| Ink {
        full: rect(s.bounds),
        clip: rect(s.content_mask.bounds),
        order: s.order,
    }));
    ink.extend(scene.polychrome_sprites.iter().map(|s| Ink {
        full: rect(s.bounds),
        clip: rect(s.content_mask.bounds),
        order: s.order,
    }));
    // A rounded box reaches the scene in pieces (its middle, its edges, some painted a layer
    // higher): quads of the same bounds, each cut down by its content mask. Put them back
    // together.
    let mut fills: Vec<Fill> = vec![];
    let mut pieces: Vec<(R, f32, bool, usize)> = vec![];
    for q in &scene.quads {
        let b = q.border_widths;
        let whole = rect(q.bounds);
        let fill = Fill {
            rect: whole.cross(rect(q.content_mask.bounds)),
            order: q.order,
            alpha: q
                .background
                .as_solid()
                .map_or(0., |c| if c.is_transparent() { 0. } else { c.a }),
            border: !q.border_color.is_transparent()
                && [b.top, b.right, b.bottom, b.left]
                    .iter()
                    .any(|w| w.as_f32() > 0.),
        };
        if fill.rect == whole {
            fills.push(fill);
            continue;
        }
        let same = pieces
            .iter()
            .find(|p| p.0 == whole && p.1 == fill.alpha && p.2 == fill.border);
        match same {
            Some(&(.., i)) => {
                fills[i].rect = fills[i].rect.around(fill.rect);
                fills[i].order = fills[i].order.min(fill.order);
            }
            None => {
                pieces.push((whole, fill.alpha, fill.border, fills.len()));
                fills.push(fill);
            }
        }
    }
    let scrollers: Vec<R> = scrollers
        .iter()
        .map(|b| R {
            x0: f32::from(b.left()),
            y0: f32::from(b.top()),
            x1: f32::from(b.right()),
            y1: f32::from(b.bottom()),
        })
        .collect();
    (ink.len(), audit(&ink, &fills, &scrollers))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> R {
        R { x0, y0, x1, y1 }
    }
    fn ink(full: R, order: u32) -> Ink {
        Ink {
            full,
            clip: r(0., 0., 500., 500.),
            order,
        }
    }

    #[test]
    fn paint_audit_flags_overlap_unless_an_opaque_fill_is_between() {
        let glyphs = [ink(r(10., 10., 18., 20.), 1), ink(r(12., 11., 20., 21.), 3)];
        assert_eq!(audit(&glyphs, &[], &[]).len(), 1);
        let cover = Fill {
            rect: r(0., 0., 100., 100.),
            order: 2,
            alpha: 1.,
            border: false,
        };
        assert!(audit(&glyphs, &[cover], &[]).is_empty());
    }

    #[test]
    fn paint_audit_flags_cut_and_spilling_glyphs() {
        let mut cut = ink(r(10., 10., 20., 20.), 2);
        cut.clip = r(0., 0., 14., 500.);
        assert!(audit(&[cut], &[], &[])[0].starts_with("text cut sideways"));
        let boxed = Fill {
            rect: r(0., 0., 100., 16.),
            order: 1,
            alpha: 1.,
            border: false,
        };
        let spill = ink(r(10., 8., 18., 22.), 2);
        assert!(audit(&[spill], &[boxed], &[])[0].starts_with("text spills"));
        assert!(audit(&[ink(r(10., 2., 18., 14.), 2)], &[boxed], &[]).is_empty());
    }
}
