//! The agent's words made ready to draw. Their source repeats text other people wrote, so
//! nothing in them is loaded: no picture, no raw markup, and a link opens only when pressed and
//! only to a web page, a mail address or an issue of this workspace. Identifiers of this
//! workspace's teams, and bare web addresses, become links.
//!
//! Owns: `shown`, `prepare`, `ISSUE`.
//! Entry points: `shown`. Not allowed: gpui, state access.
use model::markdown;
use model::richtext::{Attrs, Block, RichLayout, Run};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

/// What the address of a link to an issue starts with (an address into the app starts with `#`).
pub const ISSUE: &str = "#issue:";

/// Values kept before the cache starts over: a reply being written adds one at each look.
const KEPT: usize = 600;

type Cache = HashMap<(u64, usize), Rc<RichLayout>>;

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::new());
}

/// What to draw for `markdown` where the teams' keys are `keys`; worked out once.
pub fn shown(markdown: &str, keys: &[String]) -> Rc<RichLayout> {
    let mut hash = DefaultHasher::new();
    (markdown, keys).hash(&mut hash);
    let key = (hash.finish(), markdown.len());
    if let Some(found) = CACHE.with_borrow(|c| c.get(&key).cloned()) {
        return found;
    }
    let layout = Rc::new(prepare(markdown, keys));
    CACHE.with_borrow_mut(|c| {
        if c.len() >= KEPT {
            c.clear();
        }
        c.insert(key, layout.clone());
    });
    layout
}

/// `markdown` as text, marks and blocks, with only the links that may be followed.
pub fn prepare(markdown: &str, keys: &[String]) -> RichLayout {
    let mut layout = markdown::parse(markdown);
    // An attached picture would be shown by its line: it reads as its words instead.
    for block in &mut layout.blocks {
        if *block == Block::Image {
            *block = Block::Paragraph;
        }
    }
    for run in &mut layout.runs {
        run.attrs.mention = None;
        if run.attrs.link.as_deref().is_some_and(|url| !outside(url)) {
            run.attrs.link = None;
        }
    }
    layout.runs.retain(|r| r.attrs != Attrs::default());
    let mut found = addresses(&layout.text);
    found.extend(identifiers(&layout.text, keys));
    found.sort_by_key(|(range, _)| range.start);
    let mut taken = 0;
    for (range, url) in found {
        if range.start >= taken && free(&layout, &range) {
            taken = range.end;
            link(&mut layout.runs, range, url);
        }
    }
    layout
}

/// Whether a link may lead there.
fn outside(url: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
}

/// Whether `range` is plain running text: not code, and not a link already.
fn free(layout: &RichLayout, range: &Range<usize>) -> bool {
    let line = layout.text[..range.start].matches('\n').count();
    if matches!(layout.blocks.get(line), Some(Block::Code | Block::Diagram)) {
        return false;
    }
    !layout.runs.iter().any(|r| {
        r.range.start < range.end
            && range.start < r.range.end
            && (r.attrs.code || r.attrs.link.is_some())
    })
}

/// The bare web addresses of `text`.
fn addresses(text: &str) -> Vec<(Range<usize>, String)> {
    let mut out = vec![];
    for (at, _) in text.match_indices("http") {
        let rest = &text[at..];
        if !(rest.starts_with("https://") || rest.starts_with("http://")) {
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`'))
            .unwrap_or(rest.len());
        let mut url = &rest[..end];
        // Punctuation after an address belongs to the sentence; a bracket it opened does not.
        loop {
            let trimmed = url.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*']);
            let trimmed = match trimmed.strip_suffix(')') {
                Some(less) if trimmed.matches('(').count() < trimmed.matches(')').count() => less,
                _ => trimmed,
            };
            if trimmed.len() == url.len() {
                break;
            }
            url = trimmed;
        }
        if url
            .split_once("://")
            .is_some_and(|(_, host)| !host.is_empty())
        {
            out.push((at..at + url.len(), url.to_string()));
        }
    }
    out
}

/// The identifiers of `text` whose team key is one of `keys`.
fn identifiers(text: &str, keys: &[String]) -> Vec<(Range<usize>, String)> {
    // What would make it part of a longer word, a path or a reference.
    let joined = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '#');
    let mut out = vec![];
    for key in keys.iter().filter(|k| !k.is_empty()) {
        for (at, _) in text.match_indices(key.as_str()) {
            if text[..at].chars().next_back().is_some_and(joined) {
                continue;
            }
            let Some(number) = text[at + key.len()..].strip_prefix('-') else {
                continue;
            };
            let digits = number.bytes().take_while(u8::is_ascii_digit).count();
            let after = number[digits..].chars().next();
            if digits == 0 || after.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-')) {
                continue;
            }
            let range = at..at + key.len() + 1 + digits;
            let url = format!("{ISSUE}{}", &text[range.clone()]);
            out.push((range, url));
        }
    }
    out
}

/// Make `range` a link to `url`, keeping the marks the text there has.
fn link(runs: &mut Vec<Run>, range: Range<usize>, url: String) {
    let mut out: Vec<Run> = Vec::with_capacity(runs.len() + 2);
    // How far into the range the runs so far reach.
    let mut done = range.start;
    let linked = |attrs: &Attrs| Attrs {
        link: Some(url.clone()),
        ..attrs.clone()
    };
    for run in runs.drain(..) {
        let (a, b) = (
            run.range.start.max(range.start),
            run.range.end.min(range.end),
        );
        if a >= b {
            out.push(run);
            continue;
        }
        if run.range.start < a {
            out.push(Run {
                range: run.range.start..a,
                attrs: run.attrs.clone(),
            });
        }
        if done < a {
            out.push(Run {
                range: done..a,
                attrs: linked(&Attrs::default()),
            });
        }
        out.push(Run {
            range: a..b,
            attrs: linked(&run.attrs),
        });
        done = b;
        if b < run.range.end {
            out.push(Run {
                range: b..run.range.end,
                attrs: run.attrs,
            });
        }
    }
    if done < range.end {
        out.push(Run {
            range: done..range.end,
            attrs: linked(&Attrs::default()),
        });
    }
    out.sort_by_key(|r| r.range.start);
    *runs = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Vec<String> {
        vec!["ENG".into(), "OPS".into()]
    }

    /// Every link as (what reads as it, where it leads).
    fn links(markdown: &str) -> Vec<(String, String)> {
        let layout = prepare(markdown, &keys());
        layout
            .runs
            .iter()
            .filter_map(|r| {
                let url = r.attrs.link.clone()?;
                Some((layout.text[r.range.clone()].to_string(), url))
            })
            .collect()
    }

    fn of(text: &str, url: &str) -> (String, String) {
        (text.into(), url.into())
    }

    #[test]
    fn identifiers_of_this_workspace_become_links() {
        assert_eq!(
            links("See ENG-12, OPS-3."),
            [of("ENG-12", "#issue:ENG-12"), of("OPS-3", "#issue:OPS-3")]
        );
        assert!(links("XENG-1 ENG-1a a/ENG-2 #ENG-3 DES-4 ENG- ENG-5-b").is_empty());
        assert!(links("`ENG-1`\n\n```\nENG-2 https://a.example\n```").is_empty());
        assert_eq!(
            links("[ENG-1](https://a.example/ENG-1)"),
            [of("ENG-1", "https://a.example/ENG-1")]
        );
        // Marks stay on a linked identifier.
        let layout = prepare("**Fix ENG-7 now**", &keys());
        assert!(layout.runs.iter().all(|r| r.attrs.bold));
        assert_eq!(layout.runs.len(), 3);
    }

    #[test]
    fn bare_addresses_become_links_without_the_sentence_around_them() {
        assert_eq!(
            links("Read https://a.example/x_(y), then (see http://b.example)."),
            [
                of("https://a.example/x_(y)", "https://a.example/x_(y)"),
                of("http://b.example", "http://b.example")
            ]
        );
        assert!(links("https:// httpd http://").is_empty());
    }

    #[test]
    fn nothing_is_loaded_and_only_web_and_mail_links_stay() {
        for hostile in [
            "[a](file:///etc/passwd)",
            "[a](javascript:alert(1))",
            "[a](tracklet://invite/x)",
            "[a](#issue:ENG-1)",
        ] {
            assert!(links(hostile).is_empty(), "{hostile}");
        }
        let picture = prepare(
            "![secret](attachment:018f0000-0000-7000-8000-000000000000)",
            &keys(),
        );
        assert_eq!(picture.blocks, [Block::Paragraph]);
        assert!(picture.runs.is_empty());
        // A picture from the web is at most a link to press.
        assert_eq!(
            links("![chart](https://a.example/p.png)"),
            [of("chart", "https://a.example/p.png")]
        );
        assert_eq!(
            prepare("<img src=x onerror=1>", &keys()).text,
            "<img src=x onerror=1>"
        );
    }
}
