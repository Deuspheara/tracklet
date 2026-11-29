//! Where the bytes of one shaped line sit, and the reverse. A table row holds one shaped text
//! per cell; every other line holds one.
//! Owns: the geometry methods of `LineBox`.
use super::*;

impl LineBox {
    /// Height of the text; nothing for a line folded away.
    pub fn height(&self) -> Pixels {
        self.text_h
    }
    /// Byte just after the line's text.
    pub fn end(&self) -> usize {
        self.start + self.len
    }
    /// The room the line takes, from the top of its padding to the bottom of what hangs under it.
    pub fn top(&self) -> Pixels {
        self.y - self.pad_top
    }
    pub fn bottom(&self) -> Pixels {
        self.y + self.text_h + self.extra
    }

    fn cell_of(&self, at: usize) -> Option<&CellBox> {
        self.cells.iter().find(|c| at <= c.at + c.len)
    }

    /// Where byte `at` of the line sits, from the element's origin.
    pub fn position(&self, at: usize) -> Option<Point<Pixels>> {
        if let Some(c) = self.cell_of(at) {
            let p = c
                .line
                .position_for_index(at.saturating_sub(c.at), self.lh)?;
            return Some(point(c.x + p.x, self.y + p.y));
        }
        let p = self.line.position_for_index(at, self.lh)?;
        Some(point(p.x + self.indent, self.y + p.y))
    }

    /// The byte of the line nearest to a point given from the element's origin.
    pub fn index_at(&self, p: Point<Pixels>) -> usize {
        let y = (p.y - self.y).min(self.text_h - px(1.)).max(Pixels::ZERO);
        let closest = |line: &gpui::WrappedLine, x: Pixels| {
            let rel = point(x.max(Pixels::ZERO), y);
            line.closest_index_for_position(rel, self.lh)
                .unwrap_or_else(|e| e)
        };
        if let Some(c) = self
            .cells
            .iter()
            .find(|c| p.x < c.x - CELL_PAD + c.width)
            .or(self.cells.last())
        {
            return c.at + closest(&c.line, p.x - c.x);
        }
        closest(&self.line, p.x - self.indent)
    }

    /// The boxes covering bytes `a..b` of the line; `through` also covers its line break.
    pub(in crate::input) fn selection(
        &self,
        a: usize,
        b: usize,
        through: bool,
        width: Pixels,
    ) -> Vec<Bounds<Pixels>> {
        let mut out = vec![];
        let mut cover = |line: &gpui::WrappedLine, a: usize, b: usize, left: Pixels, open: bool| {
            let (Some(pa), Some(pb)) = (
                line.position_for_index(a, self.lh),
                line.position_for_index(b, self.lh),
            ) else {
                return;
            };
            let rows = ((pb.y - pa.y) / self.lh).round() as usize;
            for r in 0..=rows {
                let y = self.y + pa.y + self.lh * r as f32;
                let x0 = if r == 0 { pa.x } else { Pixels::ZERO } + left;
                let x1 = if r == rows && !open {
                    pb.x + left
                } else {
                    width
                };
                out.push(Bounds::from_corners(
                    point(x0, y),
                    point(x1.max(x0 + px(3.)), y + self.lh),
                ));
            }
        };
        if self.cells.is_empty() {
            cover(&self.line, a, b, self.indent, through);
        } else {
            for c in &self.cells {
                let (from, to) = (a.max(c.at), b.min(c.at + c.len));
                if from < to {
                    cover(&c.line, from - c.at, to - c.at, c.x, false);
                }
            }
        }
        out
    }

    /// Paint the text of the line.
    pub(in crate::input) fn paint_text(
        &self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.hidden {
            return;
        }
        let mut paint = |line: &gpui::WrappedLine, x: Pixels| {
            let _ = line.paint(
                point(bounds.left() + x, bounds.top() + self.y),
                self.lh,
                gpui::TextAlign::Left,
                Some(bounds),
                window,
                cx,
            );
        };
        if self.cells.is_empty() {
            paint(&self.line, self.indent);
        }
        for c in &self.cells {
            paint(&c.line, c.x);
        }
    }
}
