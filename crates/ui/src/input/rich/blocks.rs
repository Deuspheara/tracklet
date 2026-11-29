//! What blocks other than plain text need while they are shaped: a line's neighbours (sections,
//! tables, diagrams), the size of an image and the drawing of a diagram.
//! Owns: `Around`, `around`, `image_size`, `ChartArt`.
use super::*;
use model::flowchart::{Flowchart, Placed};
use std::collections::BTreeSet;

/// Padding inside a table cell.
pub(super) const CELL_PAD: Pixels = px(8.);
/// Tallest an inline image is drawn.
const IMAGE_MAX_H: f32 = 480.;
/// Room an image takes while it is being fetched.
const UNKNOWN: (f32, f32) = (240., 135.);
/// Space around a diagram.
pub(super) const CHART_PAD: f32 = 12.;

/// What a line knows from the lines around it.
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Around {
    /// Folded away with its section.
    pub hidden: bool,
    /// Which collapsible section this summary opens.
    pub toggle: Option<usize>,
    /// For a table row: whether it is the header, and the columns of its table.
    pub row: Option<(bool, usize)>,
    /// The source of the diagram ending on this line.
    pub diagram: Option<String>,
}

pub(super) fn around(lines: &[&str], blocks: &[Block], folded: &BTreeSet<usize>) -> Vec<Around> {
    let block = |n: usize| blocks.get(n).copied().unwrap_or_default();
    let mut out = vec![Around::default(); lines.len()];
    let (mut sections, mut closed) = (0, false);
    let mut n = 0;
    while n < lines.len() {
        match block(n) {
            Block::Toggle => {
                out[n].toggle = Some(sections);
                closed = folded.contains(&sections);
                sections += 1;
            }
            Block::Detail => out[n].hidden = closed,
            _ => closed = false,
        }
        let kind = block(n);
        if matches!(kind, Block::Table | Block::Diagram) {
            let mut last = n;
            while last + 1 < lines.len() && block(last + 1) == kind {
                last += 1;
            }
            if kind == Block::Table {
                let cols = lines[n..=last]
                    .iter()
                    .map(|l| l.split('\t').count())
                    .max()
                    .unwrap_or(1);
                for (k, a) in out[n..=last].iter_mut().enumerate() {
                    a.row = Some((k == 0, cols));
                }
            } else {
                out[last].diagram = Some(lines[n..=last].join("\n"));
            }
            n = last + 1;
            continue;
        }
        n += 1;
    }
    out
}

/// The size an image is drawn at: `percent` of its own width, itself capped to the column.
pub(super) fn image_size(natural: Option<(u32, u32)>, percent: u8, column: f32) -> (f32, f32) {
    let (w, h) = natural.map_or(UNKNOWN, |(w, h)| (w.max(1) as f32, h.max(1) as f32));
    let width = w.min(column) * f32::from(percent) / 100.;
    let height = width * h / w;
    if height > IMAGE_MAX_H {
        (IMAGE_MAX_H * w / h, IMAGE_MAX_H)
    } else {
        (width, height)
    }
}

/// A diagram ready to draw, or why its source could not be.
#[derive(Debug)]
pub struct ChartArt {
    /// The layout and the scale that makes it fit the column.
    pub drawing: Result<(Placed, f32), String>,
    /// Text size of the labels before scaling.
    pub size: Pixels,
}

impl ChartArt {
    pub(super) fn new(source: &str, size: Pixels, column: f32) -> ChartArt {
        let char_w = f32::from(size) * 0.56;
        let drawing = Flowchart::parse(source).map(|chart| {
            let placed = chart.layout(char_w);
            let room = (column - 2. * CHART_PAD).max(40.);
            let scale = (room / placed.width.max(1.)).min(1.);
            (placed, scale)
        });
        ChartArt { drawing, size }
    }

    /// Height of the area the drawing (or the message) takes.
    pub(super) fn height(&self, line: Pixels) -> Pixels {
        match &self.drawing {
            Ok((p, scale)) => px(p.height * scale + 2. * CHART_PAD),
            Err(_) => line + px(8.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_sections_hide_only_their_own_lines() {
        use Block::*;
        let lines = ["a", "in a", "b", "in b", "after"];
        let blocks = [Toggle, Detail, Toggle, Detail, Paragraph];
        let got = around(&lines, &blocks, &BTreeSet::from([1]));
        let hidden: Vec<bool> = got.iter().map(|a| a.hidden).collect();
        assert_eq!(hidden, [false, false, false, true, false]);
        assert_eq!(got[2].toggle, Some(1));
    }

    #[test]
    fn a_table_counts_the_columns_of_its_widest_row() {
        use Block::*;
        let got = around(
            &["a", "b\tc\td", "graph TD", "A-->B"],
            &[Table, Table, Diagram, Diagram],
            &BTreeSet::new(),
        );
        assert_eq!(
            (got[0].row, got[1].row),
            (Some((true, 3)), Some((false, 3)))
        );
        assert_eq!(got[3].diagram.as_deref(), Some("graph TD\nA-->B"));
        assert_eq!(got[2].diagram, None);
    }

    #[test]
    fn images_keep_their_shape_and_fit() {
        assert_eq!(image_size(Some((800, 400)), 50, 600.), (300., 150.));
        assert_eq!(image_size(Some((100, 50)), 100, 600.), (100., 50.));
        assert_eq!(image_size(Some((100, 2000)), 100, 600.), (24., 480.));
    }
}
