//! Which links of a rich text get a preview card (TRK-234): links to Figma, Loom, YouTube, Vimeo
//! and Miro, in order, once each, at most `MAX_CARDS`, never from code. Pure: nothing is fetched.
//! The server decides what a link previews as (`/link-preview`); this only spares it the links it
//! would refuse anyway, by host, as `crates/server/src/previews/providers.rs` does and as the web
//! app's `features/link-previews/links.ts` does.
//! Owns: `MAX_CARDS`, `may_preview`, `preview_links`.
use crate::richtext::{Block, RichLayout};

/// At most this many cards under one text.
pub const MAX_CARDS: usize = 4;

/// The longest link asked about.
const MAX_LEN: usize = 2000;

/// Hosts of the allow-listed providers.
const PREVIEW_HOSTS: [&str; 11] = [
    "figma.com",
    "www.figma.com",
    "loom.com",
    "www.loom.com",
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "youtu.be",
    "vimeo.com",
    "www.vimeo.com",
    "miro.com",
];

/// The host of `link`, lowercased, when it is an http(s) address without credentials or port.
fn host(link: &str) -> Option<String> {
    let link = link.trim();
    if link.len() > MAX_LEN {
        return None;
    }
    let (scheme, rest) = link.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if authority.is_empty() || authority.contains(['@', ':']) {
        return None;
    }
    Some(authority.to_ascii_lowercase())
}

/// Whether the server may have a preview of `link`.
pub fn may_preview(link: &str) -> bool {
    host(link).is_some_and(|h| PREVIEW_HOSTS.contains(&h.as_str()))
}

/// `link` without its fragment and without the punctuation a sentence puts after it.
fn clean(link: &str) -> &str {
    let link = link.split('#').next().unwrap_or(link);
    link.trim_end_matches([')', '.', ',', ';', ':', '!', '?'])
}

/// The bare web addresses written in `text`.
fn bare_links(text: &str) -> impl Iterator<Item = &str> {
    let stop = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'');
    let mut rest = text;
    std::iter::from_fn(move || {
        let at = ["https://", "http://"]
            .iter()
            .filter_map(|s| rest.find(s))
            .min()?;
        let from = &rest[at..];
        let end = from.find(stop).unwrap_or(from.len());
        rest = &from[end..];
        Some(&from[..end])
    })
}

/// The links of `layout` that may have a card, in the order written, once each, without their
/// fragment: those a run links to, and bare addresses in the text. Code is skipped.
pub fn preview_links(layout: &RichLayout) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut add = |link: &str| {
        let link = clean(link);
        if found.len() < MAX_CARDS && may_preview(link) && !found.iter().any(|f| f == link) {
            found.push(link.to_string());
        }
    };
    // The block of the line each byte of the text is on.
    let mut starts = vec![0];
    starts.extend(layout.text.match_indices('\n').map(|(i, _)| i + 1));
    let block = |at: usize| {
        let line = starts.partition_point(|&s| s <= at).saturating_sub(1);
        layout.blocks.get(line).copied().unwrap_or_default()
    };
    let mut seen = 0;
    for run in &layout.runs {
        let range = run.range.start.min(layout.text.len())..run.range.end.min(layout.text.len());
        // Text no run covers is plain text.
        if range.start > seen {
            plain(&layout.text, seen..range.start, &block, &mut add);
        }
        seen = seen.max(range.end);
        if run.attrs.code || block(range.start) == Block::Code {
            continue;
        }
        match &run.attrs.link {
            Some(link) => add(link),
            None => plain(&layout.text, range, &block, &mut add),
        }
    }
    if seen < layout.text.len() {
        plain(&layout.text, seen..layout.text.len(), &block, &mut add);
    }
    found
}

/// The bare addresses of `range`, line by line, leaving out lines of code.
fn plain(
    text: &str,
    range: std::ops::Range<usize>,
    block: &impl Fn(usize) -> Block,
    add: &mut impl FnMut(&str),
) {
    let Some(part) = text.get(range.clone()) else {
        return;
    };
    let mut at = range.start;
    for line in part.split('\n') {
        if block(at) != Block::Code {
            bare_links(line).for_each(&mut *add);
        }
        at += line.len() + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::richtext::{Attrs, Run};

    fn layout(text: &str, runs: Vec<Run>, blocks: Vec<Block>) -> RichLayout {
        RichLayout {
            text: text.to_string(),
            runs,
            blocks,
        }
    }

    fn run(range: std::ops::Range<usize>, attrs: Attrs) -> Run {
        Run { range, attrs }
    }

    #[test]
    fn only_allow_listed_web_addresses() {
        assert!(may_preview("https://www.figma.com/file/abc/Checkout"));
        assert!(may_preview("https://youtu.be/dQw4w9WgXcQ"));
        assert!(may_preview("HTTP://Loom.com/share/x"));
        assert!(may_preview("https://miro.com/app/board/x="));
        assert!(!may_preview("https://evil.com/figma.com"));
        assert!(!may_preview("https://figma.com.evil.com/x"));
        assert!(!may_preview("https://user:pw@figma.com/x"));
        assert!(!may_preview("https://figma.com:8443/x"));
        assert!(!may_preview("ftp://figma.com/x"));
        assert!(!may_preview("figma.com/file/x"));
        assert!(!may_preview(&format!(
            "https://figma.com/{}",
            "a".repeat(2000)
        )));
    }

    #[test]
    fn links_in_order_once_each_without_fragments_or_punctuation() {
        let text = "See https://loom.com/share/a, then https://youtu.be/v#t=3 and https://loom.com/share/a.";
        let found = preview_links(&layout(text, vec![], vec![Block::Paragraph]));
        assert_eq!(found, ["https://loom.com/share/a", "https://youtu.be/v"]);
    }

    #[test]
    fn linked_runs_count_and_code_does_not() {
        let text = "the mockup\nhttps://vimeo.com/1\nhttps://miro.com/app/board/b";
        let link = Attrs {
            link: Some("https://www.figma.com/file/k".into()),
            ..Default::default()
        };
        let code = Attrs {
            code: true,
            ..Default::default()
        };
        let runs = vec![
            run(0..10, link),
            run(10..11, Attrs::default()),
            run(11..30, Attrs::default()),
            run(31..59, code),
        ];
        let blocks = vec![Block::Paragraph, Block::Code, Block::Paragraph];
        let found = preview_links(&layout(text, runs, blocks));
        assert_eq!(found, ["https://www.figma.com/file/k"]);
    }

    #[test]
    fn at_most_four_and_other_sites_skipped() {
        let text = (1..=6)
            .map(|n| format!("https://vimeo.com/{n} https://github.com/a/b"))
            .collect::<Vec<_>>()
            .join("\n");
        let found = preview_links(&layout(&text, vec![], vec![]));
        assert_eq!(found.len(), MAX_CARDS);
        assert_eq!(found[3], "https://vimeo.com/4");
    }
}
