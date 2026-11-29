//! Markdown in and out of rich text. What agents and importers write becomes blocks and marks;
//! what they read back is markdown again, so a text survives the round trip.
//!
//! Owns: `parse` (markdown -> layout), `from_markdown` (-> stored snapshot), `replace_markdown`
//! (-> update bytes), `to_markdown` / `markdown_of` (and back), `looks_like_markdown`,
//! `unformatted` (text stored before it was converted).
//! A line break inside a paragraph stays a line break, as in issue trackers. A collapsible
//! section is `>>> summary` followed by `>>| line`s, a diagram a `mermaid` fence, and an
//! inline image `![description](attachment:<id>)` on its own line.
use crate::embed::IMAGE_SCHEME;
use crate::richtext::{self, Attrs, Block, RichLayout, Run};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

mod write;
pub use write::{markdown_of, to_markdown};

#[cfg(test)]
mod tests;

/// Spaces that stand for one level of list nesting in the stored text.
pub const INDENT: &str = "  ";

/// Stand for `>>> ` and `>>| ` while the markdown is parsed (they would read as quotes).
const SUMMARY: char = '\u{E001}';
const DETAIL: char = '\u{E002}';

/// `markdown` with the marks of collapsible sections swapped for stand-ins, outside fences.
fn stand_ins(markdown: &str) -> String {
    let mut fenced = false;
    let lines = markdown.split('\n').map(|line| {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            return line.to_string();
        }
        if let Some(rest) = line.strip_prefix(">>> ") {
            format!("{SUMMARY}{rest}")
        } else if let Some(rest) = line.strip_prefix(">>|") {
            format!("{DETAIL}{}", rest.strip_prefix(' ').unwrap_or(rest))
        } else {
            line.to_string()
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// A stored value holding `markdown` as rich text.
pub fn from_markdown(markdown: &str) -> Vec<u8> {
    if markdown.is_empty() {
        return richtext::from_plain("");
    }
    richtext::from_layout(&parse(markdown))
}

/// The update that replaces the text of `snapshot` with `markdown`.
pub fn replace_markdown(snapshot: &[u8], markdown: &str) -> Vec<u8> {
    richtext::replace_with_layout(snapshot, &parse(markdown))
}

/// A text stored without any formatting that was evidently written as markdown (by an agent or
/// an import, before they were converted): the layout it should have had. `None` leaves it be.
pub fn unformatted(layout: &RichLayout) -> Option<RichLayout> {
    let plain = layout.runs.is_empty() && layout.blocks.iter().all(|b| *b == Block::Paragraph);
    if !plain || !looks_like_markdown(&layout.text) {
        return None;
    }
    let formatted = parse(&layout.text);
    (formatted != *layout).then_some(formatted)
}

/// Whether plain text was evidently written as markdown: it uses something that reads badly
/// unformatted. A hyphen or numbered list alone reads fine and does not count.
pub fn looks_like_markdown(text: &str) -> bool {
    let line_mark = text.lines().any(|line| {
        let l = line.trim_start();
        ["# ", "## ", "### ", "- [ ] ", "- [x] ", "* [ ] "]
            .iter()
            .any(|m| {
                l.strip_prefix(m)
                    .is_some_and(|rest| !rest.trim().is_empty())
            })
            || l.starts_with("```")
    });
    line_mark
        || text.matches("**").count() >= 2
        || text.matches('`').count() >= 2
        || text.contains("](http")
}

#[derive(Default)]
struct Line {
    text: String,
    spans: Vec<(std::ops::Range<usize>, Style)>,
    block: Block,
}

#[derive(Clone)]
enum Style {
    Bold,
    Italic,
    Strike,
    Code,
    Link(String),
}

#[derive(Default)]
struct Builder {
    lines: Vec<Line>,
    open: Option<Line>,
    /// Inline styles in force, with where each began in the open line.
    styles: Vec<(Style, usize)>,
    quotes: usize,
    /// One entry per open list: whether it is numbered.
    lists: Vec<bool>,
    /// The block of the list item being read, until its first line is written.
    item: Option<Block>,
    /// The block of the lines of the code fence being read.
    code: Option<Block>,
    /// Cells already begun in the table row being read.
    cells: usize,
}

impl Builder {
    /// The block of a line starting here.
    fn block(&mut self) -> (Block, usize) {
        let depth = self.lists.len().saturating_sub(1);
        if let Some(code) = self.code {
            return (code, 0);
        }
        if let Some(b) = self.item.take() {
            return (b, depth);
        }
        if self.quotes > 0 {
            return (Block::Quote, 0);
        }
        // A further paragraph of a list item sits under it.
        (Block::Paragraph, self.lists.len())
    }

    fn line(&mut self) -> &mut Line {
        if self.open.is_none() {
            let (block, depth) = self.block();
            self.open = Some(Line {
                text: INDENT.repeat(depth),
                spans: vec![],
                block,
            });
        }
        self.open.as_mut().expect("just opened")
    }

    /// Close the open line; styles still in force go on to the next one.
    fn end_line(&mut self) {
        let Some(mut line) = self.open.take() else {
            return;
        };
        let end = line.text.len();
        for (style, from) in &mut self.styles {
            if *from < end {
                line.spans.push((*from..end, style.clone()));
            }
            *from = 0;
        }
        line.settle();
        self.lines.push(line);
    }

    /// A line break within the same block.
    fn break_line(&mut self) {
        let Some(block) = self.open.as_ref().map(|l| l.block) else {
            return;
        };
        self.end_line();
        let continued = match block {
            Block::Bullet | Block::Numbered | Block::Todo | Block::Done => {
                (Block::Paragraph, self.lists.len())
            }
            Block::H1 | Block::H2 | Block::H3 => (Block::Paragraph, 0),
            b => (b, 0),
        };
        self.open = Some(Line {
            text: INDENT.repeat(continued.1),
            spans: vec![],
            block: continued.0,
        });
    }

    fn text(&mut self, text: &str) {
        for (i, part) in text.split('\n').enumerate() {
            if i > 0 {
                if self.open.is_none() {
                    self.line();
                }
                self.break_line();
            }
            if !part.is_empty() {
                self.line().text.push_str(part);
            }
        }
    }

    fn start_style(&mut self, style: Style) {
        let at = self.line().text.len();
        self.styles.push((style, at));
    }

    fn end_style(&mut self) {
        if let Some((style, from)) = self.styles.pop()
            && let Some(line) = &mut self.open
            && from < line.text.len()
        {
            line.spans.push((from..line.text.len(), style));
        }
    }

    /// Keep the author's blank line before a block that is not inside a list or a quote.
    fn space(&mut self, source_before: &str) {
        let blank = source_before
            .trim_end_matches([' ', '\t'])
            .ends_with("\n\n");
        // The blank line under a table only ends it.
        let after_table = self.lines.last().is_some_and(|l| l.block == Block::Table);
        if blank
            && !after_table
            && self.lists.is_empty()
            && self.quotes == 0
            && !self.lines.is_empty()
        {
            self.end_line();
            self.lines.push(Line::default());
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                self.end_line();
                // A second paragraph of a quote keeps its gap.
                if self.quotes > 0 && self.lines.last().is_some_and(|l| l.block == Block::Quote) {
                    self.lines.push(Line {
                        block: Block::Quote,
                        ..Default::default()
                    });
                }
            }
            Tag::Heading { level, .. } => {
                self.end_line();
                let block = match level as u8 {
                    1 => Block::H1,
                    2 => Block::H2,
                    _ => Block::H3,
                };
                self.open = Some(Line {
                    block,
                    ..Default::default()
                });
            }
            Tag::BlockQuote(_) => {
                self.end_line();
                self.quotes += 1;
            }
            Tag::CodeBlock(kind) => {
                self.end_line();
                let diagram = matches!(&kind, CodeBlockKind::Fenced(l) if l.as_ref() == "mermaid");
                self.code = Some(if diagram { Block::Diagram } else { Block::Code });
            }
            Tag::List(first) => {
                // An item with a nested list is written before its children.
                self.end_line();
                if let Some(block) = self.item.take() {
                    self.lines.push(Line {
                        text: INDENT.repeat(self.lists.len().saturating_sub(1)),
                        block,
                        spans: vec![],
                    });
                }
                self.lists.push(first.is_some());
            }
            Tag::Item => {
                self.end_line();
                let numbered = self.lists.last().copied().unwrap_or(false);
                self.item = Some(if numbered {
                    Block::Numbered
                } else {
                    Block::Bullet
                });
            }
            Tag::Emphasis => self.start_style(Style::Italic),
            Tag::Strong => self.start_style(Style::Bold),
            Tag::Strikethrough => self.start_style(Style::Strike),
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                self.start_style(Style::Link(dest_url.to_string()))
            }
            Tag::Table(_) => self.end_line(),
            Tag::TableHead | Tag::TableRow => {
                self.end_line();
                self.cells = 0;
                self.open = Some(Line {
                    block: Block::Table,
                    ..Default::default()
                });
            }
            Tag::TableCell => {
                if self.cells > 0 {
                    self.line().text.push('\t');
                }
                self.cells += 1;
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) => self.end_line(),
            TagEnd::BlockQuote(_) => {
                self.end_line();
                self.quotes = self.quotes.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                // The fence's last break opens no line of its own.
                if self.open.as_ref().is_some_and(|l| l.text.is_empty()) {
                    self.open = None;
                } else {
                    self.end_line();
                }
                self.code = None;
            }
            TagEnd::List(_) => {
                self.end_line();
                self.lists.pop();
            }
            TagEnd::Item => {
                self.end_line();
                // An item with nothing in it is still an item.
                if let Some(block) = self.item.take() {
                    self.lines.push(Line {
                        text: INDENT.repeat(self.lists.len().saturating_sub(1)),
                        block,
                        spans: vec![],
                    });
                }
            }
            TagEnd::Image => {
                // An attached image without a description still needs text to sit on.
                let bare = matches!(
                    self.styles.last(),
                    Some((Style::Link(url), from))
                        if url.starts_with(IMAGE_SCHEME)
                            && self.open.as_ref().is_some_and(|l| l.text.len() == *from)
                );
                if bare {
                    self.text("image");
                }
                self.end_style()
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                self.end_style()
            }
            TagEnd::TableHead | TagEnd::TableRow => self.end_line(),
            _ => {}
        }
    }

    fn finish(mut self) -> RichLayout {
        self.end_line();
        let mut out = RichLayout::default();
        for (n, line) in self.lines.into_iter().enumerate() {
            if n > 0 {
                out.text.push('\n');
            }
            let base = out.text.len();
            out.text.push_str(&line.text);
            out.blocks.push(line.block);
            out.runs.extend(runs(base, &line));
        }
        if out.blocks.is_empty() {
            out.blocks.push(Block::Paragraph);
        }
        out
    }
}

impl Line {
    /// Settle what only the whole line tells: a section's stand-in, or an image on its own.
    fn settle(&mut self) {
        let section = match self.text.chars().next() {
            Some(SUMMARY) => Some((SUMMARY, Block::Toggle)),
            Some(DETAIL) => Some((DETAIL, Block::Detail)),
            _ => None,
        };
        if let Some((mark, block)) = section {
            let cut = mark.len_utf8();
            self.text.drain(..cut);
            self.block = block;
            for (range, _) in &mut self.spans {
                *range = range.start.saturating_sub(cut)..range.end.saturating_sub(cut);
            }
        }
        let whole = |(r, s): &(std::ops::Range<usize>, Style)| {
            r.start == 0
                && r.end == self.text.len()
                && matches!(s, Style::Link(u) if u.starts_with(IMAGE_SCHEME))
        };
        if self.block == Block::Paragraph && self.spans.iter().any(whole) {
            self.block = Block::Image;
        }
    }
}

/// The line's overlapping spans as separate runs of equal attributes, offset by `base`.
fn runs(base: usize, line: &Line) -> Vec<Run> {
    let mut cuts: Vec<usize> = line
        .spans
        .iter()
        .flat_map(|(r, _)| [r.start, r.end])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<Run> = vec![];
    for w in cuts.windows(2) {
        let mut attrs = Attrs::default();
        for (r, style) in &line.spans {
            if r.start <= w[0] && w[1] <= r.end {
                match style {
                    Style::Bold => attrs.bold = true,
                    Style::Italic => attrs.italic = true,
                    Style::Strike => attrs.strike = true,
                    Style::Code => attrs.code = true,
                    Style::Link(url) => attrs.link = Some(url.clone()),
                }
            }
        }
        if attrs == Attrs::default() {
            continue;
        }
        let range = base + w[0]..base + w[1];
        match out.last_mut() {
            Some(last) if last.range.end == range.start && last.attrs == attrs => {
                last.range.end = range.end
            }
            _ => out.push(Run { range, attrs }),
        }
    }
    out
}

/// `markdown` as text, inline runs and one block per line.
pub fn parse(markdown: &str) -> RichLayout {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_TABLES);
    let mut b = Builder::default();
    let markdown = &stand_ins(markdown);
    for (event, at) in Parser::new_ext(markdown, options).into_offset_iter() {
        if matches!(
            event,
            Event::Rule
                | Event::Start(
                    Tag::Paragraph
                        | Tag::Heading { .. }
                        | Tag::List(_)
                        | Tag::BlockQuote(_)
                        | Tag::CodeBlock(_)
                        | Tag::Table(_)
                )
        ) {
            b.space(&markdown[..at.start]);
        }
        match event {
            Event::Start(tag) => b.start(tag),
            Event::End(tag) => b.end(tag),
            Event::Text(t) => b.text(&t),
            Event::Code(t) => {
                b.start_style(Style::Code);
                b.text(&t);
                b.end_style();
            }
            // Raw markup is shown as written.
            Event::Html(t) | Event::InlineHtml(t) => b.text(t.trim_end_matches('\n')),
            Event::InlineMath(t) | Event::DisplayMath(t) => b.text(&t),
            Event::SoftBreak | Event::HardBreak => b.break_line(),
            Event::Rule => {
                b.end_line();
                b.lines.push(Line {
                    block: Block::Divider,
                    ..Default::default()
                });
            }
            Event::TaskListMarker(done) => {
                let block = if done { Block::Done } else { Block::Todo };
                match &mut b.open {
                    Some(line) => line.block = block,
                    None => b.item = Some(block),
                }
            }
            Event::FootnoteReference(t) => b.text(&format!("[{t}]")),
        }
    }
    b.finish()
}
