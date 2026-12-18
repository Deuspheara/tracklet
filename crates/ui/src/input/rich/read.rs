//! Read-only rendering of a stored rich value (comment bodies): text blocks, tables, images,
//! link cards, diagrams and collapsible sections (closed until opened; not stored).
//! Owns: `rich_read`. Not allowed: mutating the document.
use super::media::file_line;
use super::*;
use crate::Pressable as _;
use crate::i18n;
use gpui::{ElementId, Global, canvas, img};
use model::embed::{link_card, parse_image_url};
use model::richtext::RichLayout;
use std::collections::HashSet;
use std::rc::Rc;

/// The widest a read text is laid out at (images and diagrams are sized against it).
const COLUMN: f32 = 640.;
const BODY: f32 = 14.;

/// The sections a reader opened, by the value's key and the summary's line.
#[derive(Default)]
struct Opened(HashSet<(SharedString, usize)>);
impl Global for Opened {}

struct Line<'a> {
    n: usize,
    block: Block,
    text: &'a str,
    /// Byte of the value where the line starts.
    at: usize,
}

/// The styled runs of bytes `range` of the value.
fn runs_of(
    layout: &RichLayout,
    range: Range<usize>,
    block: Block,
    bold: bool,
    t: &Theme,
) -> Vec<TextRun> {
    let base = Font {
        family: crate::theme::FONT_UI.into(),
        features: Default::default(),
        fallbacks: None,
        weight: FontWeight(400.),
        style: FontStyle::Normal,
    };
    let mono = matches!(block, Block::Code | Block::Diagram);
    let heavy = bold || block.is_heading() || block == Block::Toggle;
    let mut cuts = vec![range.start, range.end];
    for r in &layout.runs {
        let (a, b) = (r.range.start.max(range.start), r.range.end.min(range.end));
        if a < b {
            cuts.push(a);
            cuts.push(b);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut runs = vec![];
    for w in cuts.windows(2) {
        let attrs = layout
            .runs
            .iter()
            .find(|r| r.range.start <= w[0] && w[0] < r.range.end)
            .map(|r| r.attrs.clone())
            .unwrap_or_default();
        let linkish = attrs.link.is_some() || attrs.mention.is_some();
        let color = if linkish {
            t.colors.text_link
        } else if block == Block::Done {
            t.colors.text_tertiary
        } else {
            t.colors.text
        };
        runs.push(TextRun {
            len: w[1] - w[0],
            font: font_for(&base, &attrs, if heavy { 600. } else { 400. }, mono),
            color,
            background_color: if attrs.mention.is_some() {
                Some(t.colors.accent_soft)
            } else if attrs.code && !mono {
                Some(t.colors.control)
            } else {
                None
            },
            underline: attrs.link.is_some().then(|| UnderlineStyle {
                color: Some(color),
                thickness: px(1.),
                wavy: false,
            }),
            strikethrough: attrs.strike.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        });
    }
    // An empty line still has a height.
    if runs.is_empty() {
        runs.push(TextRun {
            len: 1,
            font: base,
            color: t.colors.text,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    runs
}

struct Reader<'a> {
    layout: &'a RichLayout,
    key: SharedString,
    order: u64,
    t: Theme,
}

impl Reader<'_> {
    /// Selectable text of bytes `range`, `part` telling the texts of one line apart.
    fn text(&self, line: &Line, range: Range<usize>, part: usize, bold: bool) -> AnyElement {
        let shown = &self.layout.text[range.clone()];
        let text: SharedString = if shown.is_empty() {
            " ".into()
        } else {
            shown.to_string().into()
        };
        let n = line.n as u64 * 64 + part as u64;
        let id = ElementId::NamedInteger(self.key.clone(), n);
        let runs = runs_of(self.layout, range, line.block, bold, &self.t);
        crate::read_text(id, self.order + line.n as u64, text)
            .runs(runs)
            .into_any_element()
    }

    fn table(&self, rows: &[Line]) -> AnyElement {
        let columns = rows
            .iter()
            .map(|r| r.text.split('\t').count())
            .max()
            .unwrap_or(1);
        let border = self.t.colors.border_subtle;
        let mut table = div()
            .my(px(6.))
            .w_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_l_1()
            .border_color(border);
        for (k, row) in rows.iter().enumerate() {
            let mut at = row.at;
            let mut cells = row.text.split('\t');
            let mut line = div().flex().w_full();
            for c in 0..columns {
                let mut cell = div()
                    .flex_1()
                    .flex_basis(px(0.))
                    .min_w_0()
                    .px(px(8.))
                    .py(px(4.))
                    .border_r_1()
                    .border_b_1()
                    .border_color(border)
                    .text_size(px(BODY));
                if let Some(text) = cells.next() {
                    cell = cell.child(self.text(row, at..at + text.len(), c, k == 0));
                    at += text.len() + 1;
                }
                line = line.child(cell);
            }
            if k == 0 {
                line = line.bg(self.t.colors.group_header);
            }
            table = table.child(line);
        }
        table.into_any_element()
    }

    fn image(&self, line: &Line, cx: &App) -> Option<AnyElement> {
        let range = line.at..line.at + line.text.len();
        let (id, percent) = self
            .layout
            .runs
            .iter()
            .filter(|r| r.range.start < range.end && r.range.end > range.start)
            .find_map(|r| parse_image_url(r.attrs.link.as_deref()?))?;
        let picture = rich_image(cx, id);
        let natural = picture.as_ref().map(|p| (p.width, p.height));
        let (w, h) = image_size(natural, percent, COLUMN);
        let frame = div()
            .max_w_full()
            .w(px(w))
            .h(px(h))
            .rounded(self.t.radii.md);
        let shown = match picture {
            Some(p) => frame.child(img(p.image).size_full().rounded(self.t.radii.md)),
            None => frame.bg(self.t.colors.control),
        };
        Some(
            div()
                .my(px(4.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(shown)
                .child(
                    div()
                        .text_size(self.t.text.small)
                        .text_color(self.t.colors.text_tertiary)
                        .child(line.text.to_string()),
                )
                .into_any_element(),
        )
    }

    /// The card of a line that is a link to a file: icon, name and size.
    fn file(&self, line: &Line, cx: &App) -> Option<AnyElement> {
        let id = file_line(self.layout, line.at..line.at + line.text.len())?;
        let file = rich_file(cx, id)?;
        let size = crate::fmt_size(file.size);
        let about = format!("{}, {size}", line.text);
        let open = file.open.clone();
        Some(
            div()
                .id(ElementId::NamedInteger(
                    format!("{}-file", self.key).into(),
                    line.n as u64,
                ))
                .pressable(about)
                .my(px(4.))
                .px(px(12.))
                .py(px(8.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(self.t.radii.md)
                .border_1()
                .border_color(self.t.colors.border_subtle)
                .cursor_pointer()
                .hover(|d| d.bg(self.t.colors.row_hover))
                .on_click(move |_, _, cx| open(cx))
                .child(crate::icon(
                    crate::file_icon(&file.name, &file.content_type),
                    18.,
                    self.t.colors.text_quaternary,
                ))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(BODY))
                                .text_color(self.t.colors.text)
                                .truncate()
                                .child(line.text.to_string()),
                        )
                        .child(
                            div()
                                .text_size(self.t.text.small)
                                .text_color(self.t.colors.text_tertiary)
                                .child(size),
                        ),
                )
                .into_any_element(),
        )
    }

    fn card(&self, line: &Line) -> Option<AnyElement> {
        let card = link_card(line.text)?;
        let url = line.text.trim().to_string();
        let about = format!("{}, {}", card.site, card.title);
        Some(
            div()
                .id(ElementId::NamedInteger(
                    format!("{}-card", self.key).into(),
                    line.n as u64,
                ))
                .pressable(about)
                .my(px(4.))
                .px(px(12.))
                .py(px(8.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .rounded(self.t.radii.md)
                .border_1()
                .border_color(self.t.colors.border_subtle)
                .cursor_pointer()
                .hover(|d| d.bg(self.t.colors.row_hover))
                .on_click(move |_, _, cx| cx.open_url(&url))
                .child(
                    div()
                        .text_size(px(BODY))
                        .text_color(self.t.colors.text)
                        .truncate()
                        .child(card.title),
                )
                .child(
                    div()
                        .text_size(self.t.text.small)
                        .text_color(self.t.colors.text_tertiary)
                        .child(card.site),
                )
                .into_any_element(),
        )
    }

    fn chart(&self, source: String) -> AnyElement {
        let art = Rc::new(ChartArt::new(&source, px(BODY * 0.9), COLUMN));
        let height = art.height(px(BODY * 1.5));
        let t = self.t;
        let drawing = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let pad = px(CHART_PAD);
                let origin = point(bounds.left() + pad, bounds.top() + pad);
                paint_chart(&art, origin, &t, window, cx);
            },
        );
        div()
            .my(px(6.))
            .w_full()
            .h(height)
            .rounded(self.t.radii.md)
            .border_1()
            .border_color(self.t.colors.border_subtle)
            .overflow_hidden()
            .child(drawing.size_full())
            .into_any_element()
    }

    fn summary(&self, line: &Line, open: bool) -> AnyElement {
        let (key, n) = (self.key.clone(), line.n);
        let said = if open {
            i18n::MAC_UI_SECTION_OPEN
        } else {
            i18n::MAC_UI_SECTION_CLOSED
        };
        let label = i18n::fill(i18n::t(said), "text", line.text);
        div()
            .id(ElementId::NamedInteger(
                format!("{}-section", self.key).into(),
                n as u64,
            ))
            .pressable(label)
            .flex()
            .gap(px(6.))
            .items_start()
            .cursor_pointer()
            .text_size(px(BODY))
            .on_click(move |_, window, cx| {
                let opened = cx.default_global::<Opened>();
                if !opened.0.remove(&(key.clone(), n)) {
                    opened.0.insert((key.clone(), n));
                }
                window.refresh();
            })
            .child(
                div()
                    .w(px(16.))
                    .flex_none()
                    .text_color(self.t.colors.text_secondary)
                    .child(if open { "▾" } else { "▸" }),
            )
            .child(div().min_w_0().flex_1().child(self.text(
                line,
                line.at..line.at + line.text.len(),
                0,
                true,
            )))
            .into_any_element()
    }

    /// A line of text with the mark its block puts in front of it.
    fn row(&self, line: &Line, ordinal: usize, inside: bool) -> AnyElement {
        let t = &self.t;
        // A nested list item is stored with two spaces per level: shown as an indent.
        let depth = if line.block.is_list() {
            (line.text.len() - line.text.trim_start_matches(' ').len()) / 2
        } else {
            0
        };
        let indent = 20. * depth as f32 + if inside { 22. } else { 0. };
        let range = line.at + depth * 2..line.at + line.text.len();
        let scale = match line.block {
            Block::H1 => 1.45,
            Block::H2 => 1.25,
            Block::H3 => 1.1,
            Block::Code => 0.9,
            _ => 1.0,
        };
        let mut row = div()
            .flex()
            .flex_row()
            .items_start()
            .w_full()
            .gap(px(6.))
            .pl(px(indent));
        match line.block {
            Block::Bullet => row = row.child(div().w(px(16.)).flex_none().child("•")),
            Block::Numbered => {
                row = row.child(div().w(px(16.)).flex_none().child(format!("{ordinal}.")))
            }
            Block::Todo | Block::Done => {
                let done = line.block == Block::Done;
                row = row.child(
                    div()
                        .mt(px(4.))
                        .size(px(14.))
                        .flex_none()
                        .rounded(t.radii.sm)
                        .border_1()
                        .border_color(if done {
                            t.colors.accent
                        } else {
                            t.colors.border_strong
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(done, |d| {
                            d.bg(t.colors.accent).child(crate::icon(
                                "check",
                                11.,
                                t.colors.accent_fg,
                            ))
                        }),
                );
            }
            Block::Quote => {
                row = row.child(
                    div()
                        .w(px(2.))
                        .self_stretch()
                        .flex_none()
                        .bg(t.colors.border_strong),
                )
            }
            _ => {}
        }
        let body = div()
            .min_w_0()
            .flex_1()
            .text_size(px(BODY * scale))
            .when(line.block.is_heading(), |d| d.mt(px(6.)))
            .when(line.block == Block::Code, |d| {
                d.px(px(8.)).bg(t.colors.group_header)
            })
            .child(self.text(line, range, 0, false));
        row.child(body).into_any_element()
    }
}

/// Read-only, selectable rendering of a stored rich value (comment bodies). `key` names its
/// lines' elements; `order` places it among the other readable text of the window (see
/// `ui::read_text`): its lines take the numbers that follow, so leave room between two values.
pub fn rich_read(
    layout: &RichLayout,
    key: impl Into<SharedString>,
    order: u64,
    cx: &App,
) -> AnyElement {
    let reader = Reader {
        layout,
        key: key.into(),
        order,
        t: theme(cx),
    };
    let mut at = 0usize;
    let lines: Vec<Line> = layout
        .text
        .split('\n')
        .enumerate()
        .map(|(n, text)| {
            let block = layout.blocks.get(n).copied().unwrap_or_default();
            let line = Line { n, block, text, at };
            at += text.len() + 1;
            line
        })
        .collect();
    let opened = |n: usize| {
        cx.try_global::<Opened>()
            .is_some_and(|o| o.0.contains(&(reader.key.clone(), n)))
    };
    let mut col = div().flex().flex_col().w_full();
    let mut ordinal = 0usize;
    // Whether the section being read is open; `None` outside one.
    let mut section: Option<bool> = None;
    let mut n = 0;
    while n < lines.len() {
        let line = &lines[n];
        ordinal = if line.block == Block::Numbered {
            ordinal + 1
        } else {
            0
        };
        let run_end = |kind: Block| {
            let more = lines[n..].iter().take_while(|l| l.block == kind).count();
            n + more.max(1)
        };
        if line.block != Block::Detail {
            section = None;
        }
        let next = match line.block {
            Block::Toggle => {
                let open = opened(line.n);
                section = Some(open);
                col = col.child(reader.summary(line, open));
                n + 1
            }
            Block::Table => {
                let end = run_end(Block::Table);
                col = col.child(reader.table(&lines[n..end]));
                end
            }
            Block::Diagram => {
                let end = run_end(Block::Diagram);
                let source: Vec<&str> = lines[n..end].iter().map(|l| l.text).collect();
                col = col.child(reader.chart(source.join("\n")));
                end
            }
            Block::Divider => {
                col = col.child(
                    div()
                        .my(px(10.))
                        .h(px(1.))
                        .w_full()
                        .bg(reader.t.colors.border_strong),
                );
                n + 1
            }
            block => {
                let drawn = match block {
                    Block::Image => reader.file(line, cx).or_else(|| reader.image(line, cx)),
                    Block::Paragraph => reader.file(line, cx).or_else(|| reader.card(line)),
                    _ => None,
                };
                // A line of a closed section is not shown.
                if section != Some(false) {
                    let inside = section.is_some() && block == Block::Detail;
                    col = col.child(drawn.unwrap_or_else(|| reader.row(line, ordinal, inside)));
                }
                n + 1
            }
        };
        n = next;
    }
    col.into_any_element()
}
