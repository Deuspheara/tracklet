//! Rich text on the web API: the stored text as a list of lines, each with a block kind and
//! styled spans.
//!
//! This is the stored model itself (ADR 0014: one text, a block per line, marks over ranges)
//! written as JSON, so a browser edit loses nothing: no markdown in between, whose syntax cannot
//! carry mentions or tell a literal `# ` from a heading.
//! Owns: `Line`, `Span`, `LineKind`, `read`, `snapshot`, `replacement`, `version`.
use crate::error::{ApiError, ApiResult};
use model::markdown;
use model::markdown::INDENT;
use model::richtext::{self, Attrs, Block, Mention, RichLayout, Run};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;

/// Most text one value holds, in bytes.
const TEXT_MAX: usize = 400_000;
/// Deepest list nesting.
const INDENT_MAX: u8 = 8;

/// What a line is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    #[default]
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    Bullet,
    Numbered,
    /// An open check-list item.
    Todo,
    /// A ticked one.
    Done,
    Quote,
    Code,
    /// A horizontal rule.
    Divider,
    /// An image of an attached file: the text describes it and is linked to it.
    Image,
    /// A table row, its cells separated by tabs; the first of a run of rows is the header.
    Table,
    /// The summary line of a collapsible section.
    Toggle,
    /// A line inside the section above it.
    Detail,
    /// A line of a diagram's source.
    Diagram,
}

const KINDS: [(LineKind, Block); 16] = [
    (LineKind::Paragraph, Block::Paragraph),
    (LineKind::Heading1, Block::H1),
    (LineKind::Heading2, Block::H2),
    (LineKind::Heading3, Block::H3),
    (LineKind::Bullet, Block::Bullet),
    (LineKind::Numbered, Block::Numbered),
    (LineKind::Todo, Block::Todo),
    (LineKind::Done, Block::Done),
    (LineKind::Quote, Block::Quote),
    (LineKind::Code, Block::Code),
    (LineKind::Divider, Block::Divider),
    (LineKind::Image, Block::Image),
    (LineKind::Table, Block::Table),
    (LineKind::Toggle, Block::Toggle),
    (LineKind::Detail, Block::Detail),
    (LineKind::Diagram, Block::Diagram),
];

impl LineKind {
    fn of(block: Block) -> LineKind {
        KINDS
            .iter()
            .find(|(_, b)| *b == block)
            .map_or(LineKind::Paragraph, |(k, _)| *k)
    }

    fn block(self) -> Block {
        KINDS
            .iter()
            .find(|(k, _)| *k == self)
            .map_or(Block::Paragraph, |(_, b)| *b)
    }
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// A stretch of text styled one way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Span {
    pub text: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub strike: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub code: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// `u:<uuid>` for a person, `i:<uuid>` for an issue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention: Option<String>,
}

impl Span {
    fn attrs(&self) -> ApiResult<Attrs> {
        let mention = match self.mention.as_deref() {
            Some(m) => Some(Mention::decode(m).ok_or_else(|| ApiError::bad("unknown mention"))?),
            None => None,
        };
        Ok(Attrs {
            bold: self.bold,
            italic: self.italic,
            strike: self.strike,
            code: self.code,
            link: self.link.clone(),
            mention,
        })
    }
}

/// One line of a text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Line {
    pub kind: LineKind,
    /// How deep a list item is nested.
    #[serde(default, skip_serializing_if = "is_default")]
    pub indent: u8,
    #[serde(default)]
    pub spans: Vec<Span>,
}

/// The lines of a stored value. An empty text has none.
pub fn read(snapshot: &[u8]) -> Vec<Line> {
    if snapshot.is_empty() {
        return vec![];
    }
    let layout = richtext::layout_of(snapshot);
    if layout.text.is_empty() && layout.blocks.iter().all(|b| *b == Block::Paragraph) {
        return vec![];
    }
    let mut start = 0;
    layout
        .text
        .split('\n')
        .enumerate()
        .map(|(n, text)| {
            let block = layout.blocks.get(n).copied().unwrap_or_default();
            let indent = if block.is_list() {
                let spaces = text.len() - text.trim_start_matches(' ').len();
                (spaces / INDENT.len()).min(usize::from(INDENT_MAX)) as u8
            } else {
                0
            };
            let from = start + usize::from(indent) * INDENT.len();
            let to = start + text.len();
            start = to + 1;
            Line {
                kind: LineKind::of(block),
                indent,
                spans: spans(&layout, from, to),
            }
        })
        .collect()
}

/// The text between two byte positions, cut where its style changes.
fn spans(layout: &RichLayout, from: usize, to: usize) -> Vec<Span> {
    let mut cuts = vec![from, to];
    for run in &layout.runs {
        for at in [run.range.start, run.range.end] {
            if at > from && at < to {
                cuts.push(at);
            }
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter(|w| w[0] < w[1])
        .map(|w| {
            let attrs = layout
                .runs
                .iter()
                .find(|r| r.range.start <= w[0] && w[0] < r.range.end)
                .map(|r| r.attrs.clone())
                .unwrap_or_default();
            Span {
                text: layout.text[w[0]..w[1]].to_string(),
                bold: attrs.bold,
                italic: attrs.italic,
                strike: attrs.strike,
                code: attrs.code,
                link: attrs.link,
                mention: attrs.mention.map(|m| m.encode()),
            }
        })
        .collect()
}

/// The stored model's layout of `lines`, which come from a browser and are checked here.
fn layout(lines: &[Line]) -> ApiResult<RichLayout> {
    let mut text = String::new();
    let mut runs: Vec<Run> = vec![];
    let mut blocks = vec![];
    for (n, line) in lines.iter().enumerate() {
        if n > 0 {
            text.push('\n');
        }
        let block = line.kind.block();
        if block.is_list() {
            text.push_str(&INDENT.repeat(usize::from(line.indent.min(INDENT_MAX))));
        }
        for span in &line.spans {
            if span.text.contains(['\n', '\r']) {
                return Err(ApiError::bad("a line holds no line break"));
            }
            let from = text.len();
            text.push_str(&span.text);
            let attrs = span.attrs()?;
            if attrs != Attrs::default() && from < text.len() {
                runs.push(Run {
                    range: from..text.len(),
                    attrs,
                });
            }
        }
        if text.len() > TEXT_MAX {
            return Err(ApiError::bad("the text is too long"));
        }
        blocks.push(block);
    }
    Ok(RichLayout { text, runs, blocks })
}

/// A new stored value holding `lines`.
pub fn snapshot(lines: &[Line]) -> ApiResult<Vec<u8>> {
    if lines.is_empty() {
        return Ok(richtext::from_plain(""));
    }
    Ok(richtext::from_layout(&layout(lines)?))
}

/// The text as markdown, which templates and recurring series keep.
pub fn to_markdown(lines: &[Line]) -> ApiResult<String> {
    Ok(markdown::to_markdown(&layout(lines)?))
}

/// The lines of a markdown text.
pub fn from_markdown(text: &str) -> Vec<Line> {
    read(&markdown::from_markdown(text))
}

/// The update that replaces the text of `snapshot` with `lines`.
pub fn replacement(snapshot: &[u8], lines: &[Line]) -> ApiResult<Vec<u8>> {
    Ok(richtext::replace_with_layout(snapshot, &layout(lines)?))
}

/// Names one state of a text, so that a save can say which one it was made from.
pub fn version(lines: &[Line]) -> String {
    let json = serde_json::to_vec(lines).unwrap_or_default();
    Sha256::digest(json)
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn plain(kind: LineKind, text: &str) -> Line {
        Line {
            kind,
            indent: 0,
            spans: if text.is_empty() {
                vec![]
            } else {
                vec![Span {
                    text: text.into(),
                    ..Default::default()
                }]
            },
        }
    }

    fn round_trip(lines: &[Line]) -> Vec<Line> {
        read(&snapshot(lines).unwrap())
    }

    #[test]
    fn every_kind_reads_back_as_written() {
        let lines: Vec<Line> = KINDS
            .iter()
            .map(|(kind, _)| match kind {
                LineKind::Divider => plain(*kind, ""),
                LineKind::Table => plain(*kind, "a\tb"),
                // Text a markdown reader would take for syntax stays text.
                _ => plain(*kind, "# not > a - mark"),
            })
            .chain([plain(LineKind::Paragraph, "end")])
            .collect();
        assert_eq!(round_trip(&lines), lines);
    }

    #[test]
    fn styles_mentions_links_and_nesting_survive() {
        let span = |text: &str| Span {
            text: text.into(),
            ..Default::default()
        };
        let line = Line {
            kind: LineKind::Bullet,
            indent: 2,
            spans: vec![
                span("héllo "),
                Span {
                    bold: true,
                    italic: true,
                    ..span("both")
                },
                span(" "),
                Span {
                    mention: Some(format!("u:{}", Uuid::from_u128(7))),
                    ..span("@Ada")
                },
                Span {
                    link: Some("https://example.test".into()),
                    strike: true,
                    ..span("docs")
                },
                Span {
                    code: true,
                    ..span("x()")
                },
            ],
        };
        assert_eq!(round_trip(std::slice::from_ref(&line)), [line]);
    }

    #[test]
    fn empty_lines_and_empty_texts() {
        assert_eq!(round_trip(&[]), []);
        let lines = [
            plain(LineKind::Paragraph, "a"),
            plain(LineKind::Paragraph, ""),
            plain(LineKind::Paragraph, "b"),
        ];
        assert_eq!(round_trip(&lines), lines);
    }

    #[test]
    fn what_agents_write_in_markdown_is_read_and_saved_unchanged() {
        let stored = markdown::from_markdown(
            "# Plan\n\n- one\n    - two\n\n- [x] done\n> quote\n\n```\ncode\n```\n***\n>>> More\n>>| inside",
        );
        let lines = read(&stored);
        assert_eq!(round_trip(&lines), lines);
        let saved = richtext::merge(&stored, &replacement(&stored, &lines).unwrap());
        assert_eq!(read(&saved), lines);
        assert_eq!(
            markdown::markdown_of(&saved),
            markdown::markdown_of(&stored)
        );
    }

    #[test]
    fn a_text_ending_in_a_marked_empty_line_is_stable() {
        for last in [LineKind::Divider, LineKind::Todo, LineKind::Code] {
            let once = round_trip(&[plain(LineKind::Paragraph, "a"), plain(last, "")]);
            assert_eq!(round_trip(&once), once, "{last:?}");
        }
    }

    #[test]
    fn what_a_line_cannot_hold_is_refused() {
        let broken = plain(LineKind::Paragraph, "two\nlines");
        assert!(snapshot(&[broken]).is_err());
        let mut nobody = plain(LineKind::Paragraph, "@x");
        nobody.spans[0].mention = Some("u:nobody".into());
        assert!(snapshot(&[nobody]).is_err());
    }

    #[test]
    fn versions_tell_texts_apart() {
        let (a, b) = (plain(LineKind::Paragraph, "a"), plain(LineKind::Quote, "a"));
        assert_eq!(
            version(std::slice::from_ref(&a)),
            version(std::slice::from_ref(&a))
        );
        assert_ne!(version(&[a]), version(&[b]));
    }
}
