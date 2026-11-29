//! Rich text written back as markdown.
//! Owns: `to_markdown`, `markdown_of`.
use super::INDENT;
use crate::richtext::{self, Attrs, Block, RichLayout};

/// A stored value as markdown.
pub fn markdown_of(snapshot: &[u8]) -> String {
    to_markdown(&richtext::layout_of(snapshot))
}

/// `layout` as markdown that [`super::parse`] reads back the same way.
pub fn to_markdown(layout: &RichLayout) -> String {
    let mut out: Vec<String> = vec![];
    let mut number: Vec<usize> = vec![];
    let mut before: Option<Block> = None;
    let mut start = 0;
    for (n, line) in layout.text.split('\n').enumerate() {
        let block = layout.blocks.get(n).copied().unwrap_or_default();
        let at = start;
        start += line.len() + 1;
        let listed = block.is_list();
        let depth = if listed {
            line.len() - line.trim_start_matches(' ').len()
        } else {
            0
        } / INDENT.len();
        let body_at = depth * INDENT.len();
        if block != Block::Numbered {
            number.truncate(if listed { depth } else { 0 });
        }
        // Fences open and close around a run of code or diagram lines.
        let fence = |b: Block| match b {
            Block::Code => Some("```"),
            Block::Diagram => Some("```mermaid"),
            _ => None,
        };
        if before.and_then(fence).is_some() && before != Some(block) {
            out.push("```".into());
        }
        if let Some(open) = fence(block) {
            if before != Some(block) {
                out.push(open.into());
            }
            out.push(line.to_string());
            before = Some(block);
            continue;
        }
        if block == Block::Table {
            let mut cell_at = at;
            let cells: Vec<String> = line
                .split('\t')
                .map(|cell| {
                    let text = inline(layout, cell_at, cell, block).replace('|', "\\|");
                    cell_at += cell.len() + 1;
                    text
                })
                .collect();
            out.push(format!("| {} |", cells.join(" | ")));
            if before != Some(Block::Table) {
                out.push(format!("|{}", " --- |".repeat(cells.len())));
            }
            before = Some(block);
            continue;
        }
        // A line right under a table would be read as another of its rows.
        if before == Some(Block::Table) && !line.is_empty() {
            out.push(String::new());
        }
        // Without a blank line, text after a list or a quote would be read as part of it.
        let lazy = matches!(before, Some(b) if b.is_list() || b == Block::Quote);
        if block == Block::Paragraph && lazy && !line.is_empty() && !line.starts_with(INDENT) {
            out.push(String::new());
        }
        let body = inline(layout, at + body_at, &line[body_at..], block);
        let indent = "    ".repeat(depth);
        out.push(match block {
            Block::H1 => format!("# {body}"),
            Block::H2 => format!("## {body}"),
            Block::H3 => format!("### {body}"),
            Block::Bullet => format!("{indent}- {body}"),
            Block::Numbered => {
                number.resize(depth + 1, 0);
                number[depth] += 1;
                format!("{indent}{}. {body}", number[depth])
            }
            Block::Todo => format!("{indent}- [ ] {body}"),
            Block::Done => format!("{indent}- [x] {body}"),
            Block::Quote => format!("> {body}"),
            // Not "---": under a line of text that makes a heading.
            Block::Divider => "***".into(),
            Block::Toggle => format!(">>> {body}"),
            Block::Detail => format!(">>| {body}"),
            Block::Image => {
                let url = layout
                    .runs
                    .iter()
                    .filter(|r| r.range.start < at + line.len() && r.range.end > at)
                    .find_map(|r| r.attrs.link.clone());
                match url {
                    Some(url) => format!("![{}]({url})", escape(line)),
                    None => escape_start(body),
                }
            }
            _ => escape_start(body),
        });
        before = Some(block);
    }
    if matches!(before, Some(Block::Code | Block::Diagram)) {
        out.push("```".into());
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out.join("\n")
}

/// A paragraph that begins like a heading, a list or a quote stays a paragraph.
fn escape_start(body: String) -> String {
    let marks = ["# ", "## ", "### ", "- ", "+ ", "> ", ">>> ", ">>|"];
    if marks.iter().any(|m| body.starts_with(m)) {
        return format!("\\{body}");
    }
    if let Some((n, rest)) = body.split_once(". ")
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
    {
        return format!("{n}\\. {rest}");
    }
    body
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '`' | '[' | ']') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// One line's text with its marks.
fn inline(layout: &RichLayout, base: usize, line: &str, block: Block) -> String {
    let end = base + line.len();
    let mut cuts = vec![base, end];
    for r in &layout.runs {
        for at in [r.range.start, r.range.end] {
            if at > base && at < end {
                cuts.push(at);
            }
        }
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out = String::new();
    for w in cuts.windows(2) {
        let text = &line[w[0] - base..w[1] - base];
        let attrs = layout
            .runs
            .iter()
            .find(|r| r.range.start <= w[0] && w[0] < r.range.end)
            .map(|r| r.attrs.clone())
            .unwrap_or_default();
        out.push_str(&styled(text, &attrs, block));
    }
    out
}

fn styled(text: &str, a: &Attrs, block: Block) -> String {
    // Marks hug words: "**bold **" is not bold.
    let core = text.trim();
    if core.is_empty() {
        return text.to_string();
    }
    let lead = &text[..text.len() - text.trim_start().len()];
    let tail = &text[text.trim_end().len()..];
    let mut s = if a.code {
        format!("`{core}`")
    } else {
        escape(core)
    };
    if a.strike {
        s = format!("~~{s}~~");
    }
    if a.italic {
        s = format!("*{s}*");
    }
    if a.bold && !block.is_heading() {
        s = format!("**{s}**");
    }
    if let Some(url) = &a.link {
        s = format!("[{s}]({url})");
    }
    format!("{lead}{s}{tail}")
}
