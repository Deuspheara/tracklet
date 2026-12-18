//! Shaping the lines of an editor with their block metrics (`shape_lines`). Not allowed:
//! mutating the document.
use super::media::file_of;
use super::*;
use model::embed::{link_card, parse_image_url};
use std::rc::Rc;

/// A line with nothing in it but what its place gives it.
fn empty_box(line: gpui::WrappedLine, lh: Pixels, size: Pixels) -> LineBox {
    LineBox {
        start: 0,
        len: 0,
        line,
        cells: vec![],
        lh,
        indent: px(0.),
        y: px(0.),
        pad_top: px(0.),
        text_h: lh,
        extra: px(0.),
        hidden: false,
        block: Block::Paragraph,
        ordinal: 0,
        size,
        art: Art::None,
    }
}

impl TextInput {
    /// Shape `range` of the content as one wrapped text.
    #[allow(clippy::too_many_arguments)]
    fn shape(
        &self,
        range: Range<usize>,
        size: Pixels,
        base: &Font,
        color: Hsla,
        weight: f32,
        mono: bool,
        wrap: Option<Pixels>,
        t: &Theme,
        window: &mut Window,
    ) -> Option<gpui::WrappedLine> {
        let text = self.shown()[range.clone()].to_string();
        let mut base_weighted = base.clone();
        base_weighted.weight = FontWeight(weight.max(base.weight.0));
        let runs = if text.is_empty() {
            vec![TextRun {
                len: 0,
                font: base_weighted,
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            }]
        } else {
            self.line_runs(t, range, base, color, weight, mono)
        };
        // A tab separates cells and is never inside one; elsewhere it shows as a space.
        let text = text.replace('\t', " ");
        window
            .text_system()
            .shape_text(text.into(), size, &runs, wrap, None)
            .ok()?
            .into_iter()
            .next()
    }
}

/// Shape every hard line with its block metrics.
pub(in crate::input) fn shape_lines(
    input: &Entity<TextInput>,
    width: Option<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<LineBox> {
    let i = input.read(cx);
    let t = theme(cx);
    let style = window.text_style();
    let bs = style.font_size.to_pixels(window.rem_size());
    let bl = window.line_height();
    let base_font = style.font();
    let wrapw = |indent: Pixels| {
        if i.multiline || i.wrap {
            width.map(|w| (w - indent).max(px(20.)))
        } else {
            None
        }
    };
    let column = width.map_or(400., f32::from);
    let mut out: Vec<LineBox> = vec![];
    if i.content.is_empty() {
        let run = TextRun {
            len: i.placeholder.len(),
            font: base_font,
            color: t.colors.faint,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_text(i.placeholder.clone(), bs, &[run], wrapw(px(0.)), None)
            .unwrap_or_default();
        let mut y = Pixels::ZERO;
        let mut start = 0;
        for l in shaped {
            let len = l.len();
            let h = l.size(bl).height;
            let mut b = empty_box(l, bl, bs);
            (b.start, b.len, b.y, b.text_h) = (start, len, y, h);
            out.push(b);
            y += h;
            start += len + 1;
        }
        return out;
    }
    let lines: Vec<&str> = i.content.split('\n').collect();
    let blocks: &[Block] = if i.rich { &i.blocks } else { &[] };
    let near = around(&lines, blocks, &i.folded);
    let mut y = Pixels::ZERO;
    let mut ordinal = 0usize;
    let mut start = 0usize;
    for ((n, line_text), near) in lines.iter().enumerate().zip(near) {
        let block = blocks.get(n).copied().unwrap_or_default();
        let range = start..start + line_text.len();
        start = range.end + 1;
        let (size, lh, weight, mono, pad, mut indent) = if i.rich {
            metrics(block, bs, bl)
        } else {
            (bs, bl, 400., false, px(0.), px(0.))
        };
        ordinal = if block == Block::Numbered {
            ordinal + 1
        } else {
            0
        };
        let mut pad = if n == 0 { px(0.) } else { pad };
        let color = match block {
            Block::H1 | Block::H2 | Block::H3 => t.colors.text,
            Block::Done => t.colors.text_tertiary,
            Block::Image => t.colors.text_tertiary,
            _ => style.color,
        };
        let mut extra = px(0.);
        let mut art = Art::None;
        // A line that links to a file shows its card, however the line was stored.
        let links = i
            .runs
            .iter()
            .filter_map(|r| Some((&r.range, r.attrs.link.as_deref()?)));
        let file = matches!(block, Block::Paragraph | Block::Image)
            .then(|| file_of(links, range.clone()))
            .flatten()
            .filter(|_| i.rich)
            .and_then(|id| Some((id, rich_file(cx, id)?)));
        match block {
            _ if file.is_some() => {
                if let Some((id, file)) = file {
                    indent = px(40.);
                    pad += px(6.);
                    extra = bl + px(6.);
                    art = Art::File {
                        id,
                        icon: crate::file_icon(&file.name, &file.content_type),
                        size: crate::fmt_size(file.size).into(),
                    };
                }
            }
            Block::Image => {
                let linked = i
                    .runs
                    .iter()
                    .filter(|r| r.range.start < range.end.max(range.start + 1))
                    .filter(|r| r.range.end > range.start)
                    .find_map(|r| parse_image_url(r.attrs.link.as_deref()?));
                if let Some((id, stored)) = linked {
                    let percent = i
                        .resizing
                        .filter(|r| r.start == range.start)
                        .map_or(stored, |r| r.percent);
                    let natural = rich_image(cx, id).map(|p| (p.width, p.height));
                    let (w, h) = image_size(natural, percent, column);
                    pad += px(h + 4.);
                    art = Art::Image {
                        id,
                        percent,
                        width: px(w),
                        height: px(h),
                    };
                }
            }
            Block::Paragraph if i.rich => {
                if let Some(card) = link_card(line_text) {
                    indent = px(12.);
                    pad += px(6.);
                    extra = bl + px(6.);
                    art = Art::Card(card);
                }
            }
            _ => {}
        }
        if let Some(section) = near.toggle {
            art = Art::Toggle {
                section,
                open: !i.folded.contains(&section),
            };
        }
        if let Some(source) = &near.diagram {
            let chart = ChartArt::new(source, bs * 0.9, column);
            extra = chart.height(bl) + px(6.);
            art = Art::Chart(Rc::new(chart));
        }
        let mut cells = vec![];
        let (line, text_h) = match near.row {
            Some((header, columns)) => {
                let cell_w = px(column / columns.max(1) as f32);
                let weight = if header { 600. } else { weight };
                let mut at = 0;
                let mut tallest = lh;
                for (k, cell) in line_text.split('\t').enumerate() {
                    let from = range.start + at;
                    let wrap = Some((cell_w - CELL_PAD * 2.).max(px(20.)));
                    if let Some(line) = i.shape(
                        from..from + cell.len(),
                        size,
                        &base_font,
                        color,
                        weight,
                        mono,
                        wrap,
                        &t,
                        window,
                    ) {
                        tallest = tallest.max(line.size(lh).height);
                        cells.push(CellBox {
                            at,
                            len: cell.len(),
                            x: cell_w * k as f32 + CELL_PAD,
                            width: cell_w,
                            line,
                        });
                    }
                    at += cell.len() + 1;
                }
                pad += px(5.);
                extra = px(5.);
                art = Art::Row {
                    header,
                    columns,
                    cell: cell_w,
                };
                let empty = range.start..range.start;
                let blank = i.shape(
                    empty, size, &base_font, color, weight, mono, None, &t, window,
                );
                (blank, tallest)
            }
            None => {
                let shaped = i.shape(
                    range.clone(),
                    size,
                    &base_font,
                    color,
                    weight,
                    mono,
                    wrapw(indent),
                    &t,
                    window,
                );
                let h = shaped.as_ref().map_or(lh, |l| l.size(lh).height);
                (shaped, h)
            }
        };
        let Some(line) = line else {
            continue;
        };
        let mut b = empty_box(line, lh, size);
        b.start = range.start;
        b.len = range.len();
        b.cells = cells;
        b.indent = indent;
        b.block = block;
        b.ordinal = ordinal;
        if near.hidden {
            b.hidden = true;
            (b.y, b.text_h) = (y, px(0.));
        } else {
            y += pad;
            (b.y, b.pad_top, b.text_h, b.extra, b.art) = (y, pad, text_h, extra, art);
            y += text_h + extra;
        }
        out.push(b);
    }
    out
}
