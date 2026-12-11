//! Markdown as a reading column: what a chat answer looks like. Blocks stand apart, code sits in
//! a box with its copy button, tables are ruled, lists hang their marks, links open on a click.
//! Props: the parsed layout (`model::markdown::parse`), a key naming its elements, its place in
//! reading order, `Voice`, what opening a link does.
//! States: text is selectable (`read_text`); a link has a pointer, its address in a tooltip and a
//! focus ring; the copy button of code is a ghost icon button.
//! It loads nothing: an image line reads as its words and a diagram as its source.
//! Entry points: `markdown`, `MARKDOWN_LINES`.
use super::icon_button::icon_btn;
use super::read_text::{OpenLink, TextLink, read_text};
use super::tooltip::TooltipExt as _;
use crate::i18n;
use crate::theme::*;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClipboardItem, ElementId, Font, FontStyle, FontWeight, Hsla, SharedString,
    StrikethroughStyle, TextRun, UnderlineStyle, div, px, relative,
};
use model::richtext::{Attrs, Block, RichLayout};
use std::ops::Range;

/// Lines of one value that get a place of their own in reading order: leave this much room
/// between two values.
pub const MARKDOWN_LINES: u64 = 4096;

/// Spaces that stand for one level of list nesting (`model::markdown::INDENT`).
const LEVEL: usize = model::markdown::INDENT.len();

/// How loud the text is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Voice {
    /// An answer.
    #[default]
    Answer,
    /// What led to it: smaller and quieter.
    Aside,
}

struct Line<'a> {
    n: usize,
    block: Block,
    text: &'a str,
    /// Byte of the value where the line starts.
    at: usize,
}

impl Line<'_> {
    fn blank(&self) -> bool {
        self.block == Block::Paragraph && self.text.trim().is_empty()
    }

    /// Levels of nesting: the spaces a list line is stored with.
    fn depth(&self) -> usize {
        (self.text.len() - self.text.trim_start_matches(' ').len()) / LEVEL
    }
}

/// The number of each numbered line (0 for the others). A list goes on counting across the
/// code that stands between two of its items; anything else ends it.
fn numbers(lines: &[Line]) -> Vec<usize> {
    // The number reached at each level.
    let mut counts: Vec<usize> = vec![];
    lines
        .iter()
        .map(|line| {
            match kind(line.block, line.text) {
                Kind::List if line.block != Block::Paragraph => {
                    let depth = line.depth();
                    counts.resize(depth + 1, 0);
                    counts[depth] = match line.block {
                        Block::Numbered => counts[depth] + 1,
                        _ => 0,
                    };
                    return counts[depth];
                }
                Kind::List | Kind::Code => {}
                _ if line.blank() => {}
                _ => counts.clear(),
            }
            0
        })
        .collect()
}

/// What stands together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Words,
    Heading,
    List,
    Quote,
    Code,
    Table,
    Rule,
}

fn kind(block: Block, text: &str) -> Kind {
    match block {
        Block::H1 | Block::H2 | Block::H3 => Kind::Heading,
        Block::Bullet | Block::Numbered | Block::Todo | Block::Done => Kind::List,
        Block::Quote => Kind::Quote,
        Block::Code | Block::Diagram => Kind::Code,
        Block::Table => Kind::Table,
        Block::Divider => Kind::Rule,
        // A further paragraph of a list item sits under it.
        Block::Paragraph if text.starts_with(model::markdown::INDENT) => Kind::List,
        _ => Kind::Words,
    }
}

struct Reader<'a> {
    layout: &'a RichLayout,
    key: SharedString,
    order: u64,
    voice: Voice,
    open: OpenLink,
    t: Theme,
}

impl Reader<'_> {
    fn ink(&self) -> Hsla {
        match self.voice {
            Voice::Answer => self.t.colors.text,
            Voice::Aside => self.t.colors.text_tertiary,
        }
    }

    /// Text size and line height of running text.
    fn size(&self) -> (f32, f32) {
        match self.voice {
            Voice::Answer => (14., 22.),
            Voice::Aside => (13., 20.),
        }
    }

    fn run(&self, len: usize, attrs: &Attrs, bold: bool, code_block: bool) -> TextRun {
        let t = &self.t;
        let mono = attrs.code || code_block;
        let link = attrs.link.is_some();
        // A link into the app reads as a chip, one to the web as an underlined address.
        let inside = attrs.link.as_deref().is_some_and(|u| !u.contains("//"));
        let color = if link { t.colors.text_link } else { self.ink() };
        TextRun {
            len,
            font: Font {
                family: if mono { FONT_MONO } else { FONT_UI }.into(),
                features: Default::default(),
                fallbacks: None,
                weight: FontWeight(if attrs.bold || bold {
                    600.
                } else if inside {
                    500.
                } else {
                    400.
                }),
                style: if attrs.italic {
                    FontStyle::Italic
                } else {
                    FontStyle::Normal
                },
            },
            color,
            background_color: (inside || (attrs.code && !code_block))
                .then_some(t.colors.control_active),
            underline: (link && !inside).then(|| UnderlineStyle {
                color: Some(color.opacity(0.6)),
                thickness: px(1.),
                wavy: false,
            }),
            strikethrough: attrs.strike.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        }
    }

    /// Selectable text of bytes `range`, with its marks and links; `part` tells the texts of one
    /// line apart.
    fn text(&self, line: &Line, range: Range<usize>, part: usize, bold: bool) -> AnyElement {
        let code = matches!(line.block, Block::Code | Block::Diagram);
        let mut cuts = vec![range.start, range.end];
        for r in &self.layout.runs {
            let (a, b) = (r.range.start.max(range.start), r.range.end.min(range.end));
            if a < b {
                cuts.extend([a, b]);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        let mut runs = vec![];
        let mut links: Vec<TextLink> = vec![];
        for w in cuts.windows(2) {
            let attrs = self
                .layout
                .runs
                .iter()
                .find(|r| r.range.start <= w[0] && w[0] < r.range.end)
                .map(|r| r.attrs.clone())
                .unwrap_or_default();
            runs.push(self.run(w[1] - w[0], &attrs, bold, code));
            let Some(url) = attrs.link else { continue };
            let here = w[0] - range.start..w[1] - range.start;
            match links.last_mut() {
                // Bold words inside a link are still the same link.
                Some(last) if last.range.end == here.start && last.url == url => {
                    last.range.end = here.end;
                }
                _ => links.push(TextLink {
                    range: here,
                    url: url.into(),
                }),
            }
        }
        let mut shown: SharedString = self.layout.text[range].to_string().into();
        // An empty line still has a height.
        if shown.is_empty() {
            shown = " ".into();
            runs = vec![self.run(1, &Attrs::default(), false, code)];
        }
        let n = line.n as u64 * 64 + part as u64;
        let id = ElementId::NamedInteger(self.key.clone(), n);
        read_text(id, self.order + line.n as u64, shown)
            .runs(runs)
            .links(links, self.open.clone())
            .into_any_element()
    }

    fn whole(&self, line: &Line, bold: bool) -> AnyElement {
        self.text(line, line.at..line.at + line.text.len(), 0, bold)
    }

    fn words(&self, lines: &[Line]) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .children(lines.iter().map(|l| self.whole(l, false)))
            .into_any_element()
    }

    fn heading(&self, line: &Line) -> AnyElement {
        let (size, height) = match (self.voice, line.block) {
            (Voice::Aside, _) => self.size(),
            (_, Block::H1) => (18., 26.),
            (_, Block::H2) => (16., 24.),
            _ => self.size(),
        };
        div()
            .pt(px(4.))
            .text_size(px(size))
            .line_height(px(height))
            .child(self.whole(line, true))
            .into_any_element()
    }

    fn list(&self, lines: &[Line], numbers: &[usize]) -> AnyElement {
        let t = &self.t;
        let height = self.size().1;
        let mut list = div().flex().flex_col().gap(px(3.));
        for (line, number) in lines.iter().zip(numbers) {
            let depth = line.depth();
            let mark = div()
                .flex_none()
                .min_w(px(18.))
                .h(px(height))
                .flex()
                .items_center();
            let mark = match line.block {
                Block::Bullet => mark.child(
                    div()
                        .ml(px(4.))
                        .size(px(4.))
                        .rounded_full()
                        .bg(t.colors.text_tertiary),
                ),
                Block::Numbered => mark
                    .text_color(t.colors.text_tertiary)
                    .child(format!("{number}.")),
                Block::Todo | Block::Done => {
                    let done = line.block == Block::Done;
                    let border = if done {
                        t.colors.accent
                    } else {
                        t.colors.border_strong
                    };
                    mark.child(
                        div()
                            .size(px(14.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(done, |d| {
                                d.bg(t.colors.accent).child(super::icon::icon(
                                    "check",
                                    11.,
                                    t.colors.accent_fg,
                                ))
                            }),
                    )
                }
                // A further paragraph of an item: the room of its mark, one level up.
                _ => mark,
            };
            let level = if line.block == Block::Paragraph {
                depth.saturating_sub(1)
            } else {
                depth
            };
            let skip = (depth * LEVEL).min(line.text.len());
            list = list.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .pl(px(22. * level as f32))
                    .child(mark)
                    .child(div().flex_1().min_w_0().child(self.text(
                        line,
                        line.at + skip..line.at + line.text.len(),
                        0,
                        false,
                    ))),
            );
        }
        list.into_any_element()
    }

    fn quote(&self, lines: &[Line]) -> AnyElement {
        div()
            .pl(px(12.))
            .border_l_2()
            .border_color(self.t.colors.border_strong)
            .flex()
            .flex_col()
            .children(lines.iter().map(|l| self.whole(l, false)))
            .into_any_element()
    }

    fn code(&self, lines: &[Line], cx: &App) -> AnyElement {
        let t = &self.t;
        let source: Vec<&str> = lines.iter().map(|l| l.text).collect();
        let source = source.join("\n");
        let first = lines.first().map_or(0, |l| l.n);
        let id = ElementId::NamedInteger(format!("{}-copy", self.key).into(), first as u64);
        let copy = icon_btn(id, "copy", cx)
            .tooltip_with_shortcut(i18n::t(i18n::MAC_UI_COPY_CODE), None)
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(source.clone()));
                crate::announce(i18n::t(i18n::MAC_UI_CODE_COPIED));
            });
        div()
            .relative()
            .w_full()
            .px(px(12.))
            .py(px(10.))
            .pr(px(40.))
            .rounded(t.radii.md)
            .border_1()
            .border_color(t.colors.border_panel)
            .bg(t.colors.raised)
            .text_size(px(12.5))
            .line_height(px(19.))
            .flex()
            .flex_col()
            .children(lines.iter().map(|l| self.whole(l, false)))
            .child(div().absolute().top(px(6.)).right(px(6.)).child(copy))
            .into_any_element()
    }

    fn table(&self, rows: &[Line]) -> AnyElement {
        let columns = rows
            .iter()
            .map(|r| r.text.split('\t').count())
            .max()
            .unwrap_or(1);
        // Each column's share follows its longest cell, within reason.
        let widths: Vec<f32> = (0..columns)
            .map(|c| {
                let longest = rows
                    .iter()
                    .filter_map(|r| r.text.split('\t').nth(c))
                    .map(|cell| cell.chars().count())
                    .max()
                    .unwrap_or(0);
                longest.clamp(6, 40) as f32
            })
            .collect();
        let total: f32 = widths.iter().sum();
        let border = self.t.colors.border_subtle;
        let mut table = div()
            .w_full()
            .flex()
            .flex_col()
            .rounded(self.t.radii.md)
            .border_1()
            .border_color(self.t.colors.border_panel)
            .overflow_hidden()
            .text_size(self.t.text.body)
            .line_height(px(20.));
        for (k, row) in rows.iter().enumerate() {
            let mut at = row.at;
            let mut cells = row.text.split('\t');
            let mut line = div().flex().w_full();
            for (c, width) in widths.iter().enumerate() {
                let mut cell = div()
                    .flex_none()
                    .w(relative(width / total))
                    .min_w_0()
                    .px(px(10.))
                    .py(px(5.));
                if let Some(text) = cells.next() {
                    cell = cell.child(self.text(row, at..at + text.len(), c, k == 0));
                    at += text.len() + 1;
                }
                line = line.child(cell);
            }
            table = table.child(
                line.when(k == 0, |d| d.bg(self.t.colors.group_header))
                    .when(k > 0, |d| d.border_t_1().border_color(border)),
            );
        }
        table.into_any_element()
    }
}

/// `layout` as blocks of a reading column. `key` names its elements; `order` places it among the
/// other readable text of the window and its lines take the [`MARKDOWN_LINES`] numbers after it.
/// `open` is told the address of a link that was clicked.
pub fn markdown(
    layout: &RichLayout,
    key: impl Into<SharedString>,
    order: u64,
    voice: Voice,
    open: OpenLink,
    cx: &App,
) -> AnyElement {
    let reader = Reader {
        layout,
        key: key.into(),
        order,
        voice,
        open,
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
    let numbers = numbers(&lines);
    let (size, height) = reader.size();
    let mut column = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(10.))
        .text_size(px(size))
        .line_height(px(height))
        .text_color(reader.ink());
    let mut n = 0;
    while n < lines.len() {
        // A blank line only separates, and the column's gap already does.
        if lines[n].blank() {
            n += 1;
            continue;
        }
        let of = kind(lines[n].block, lines[n].text);
        let mut end = n + 1;
        // Headings and rules stand alone.
        if !matches!(of, Kind::Heading | Kind::Rule) {
            while end < lines.len()
                && !lines[end].blank()
                && kind(lines[end].block, lines[end].text) == of
            {
                end += 1;
            }
        }
        let group = &lines[n..end];
        column = column.child(match of {
            Kind::Words => reader.words(group),
            Kind::Heading => reader.heading(&group[0]),
            Kind::List => reader.list(group, &numbers[n..end]),
            Kind::Quote => reader.quote(group),
            Kind::Code => reader.code(group, cx),
            Kind::Table => reader.table(group),
            Kind::Rule => div()
                .my(px(4.))
                .h(px(1.))
                .w_full()
                .bg(reader.t.colors.border_strong)
                .into_any_element(),
        });
        n = end;
    }
    column.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_counts_on_across_the_code_of_an_item() {
        let of = |markdown: &str| -> Vec<usize> {
            let layout = model::markdown::parse(markdown);
            let mut at = 0;
            let lines: Vec<Line> = layout
                .text
                .split('\n')
                .zip(&layout.blocks)
                .enumerate()
                .map(|(n, (text, &block))| {
                    let line = Line { n, block, text, at };
                    at += text.len() + 1;
                    line
                })
                .collect();
            numbers(&lines).into_iter().filter(|n| *n > 0).collect()
        };
        let steps = "1. Run:\n\n   ```\n   make\n   ```\n\n2. Then:\n\n```\ntest\n```\n\n3. Ship";
        assert_eq!(of(steps), [1, 2, 3]);
        assert_eq!(of("1. a\n2. b\n\nThen again:\n\n1. c"), [1, 2, 1]);
        assert_eq!(of("1. a\n   1. b\n   2. c\n2. d"), [1, 1, 2, 2]);
    }

    #[test]
    fn lines_stand_together_by_what_they_are() {
        let layout = model::markdown::parse(
            "# Plan\n\n- one\n\n  still one\n- two\n\n```\ncode\n```\n\n| a |\n|---|\n| b |",
        );
        let kinds: Vec<Kind> = layout
            .text
            .split('\n')
            .zip(&layout.blocks)
            .filter(|(text, block)| !(**block == Block::Paragraph && text.trim().is_empty()))
            .map(|(text, block)| kind(*block, text))
            .collect();
        assert_eq!(kinds[0], Kind::Heading);
        assert_eq!(kinds.iter().filter(|k| **k == Kind::List).count(), 3);
        assert_eq!(
            kinds[kinds.len() - 3..],
            [Kind::Code, Kind::Table, Kind::Table]
        );
    }
}
