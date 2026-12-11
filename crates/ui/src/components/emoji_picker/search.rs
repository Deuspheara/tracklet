//! Emoji lookup over the catalog and the sections the picker shows for a query.
//! Owns: `Section`, `sections`, `emoji_name`. Not allowed: drawing.
use super::data::CATALOG;
use crate::i18n;
use gpui::SharedString;

/// Offered under "Frequently used" until the viewer has reactions of their own.
const FREQUENT: [&str; 8] = ["👍", "👎", "😄", "🎉", "😕", "❤️", "🚀", "👀"];

/// A titled block of the grid.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Section {
    pub(super) title: &'static str,
    pub(super) emoji: Vec<SharedString>,
}

/// Name of `emoji` ("thumbs up"), if the catalog has it.
pub fn emoji_name(emoji: &str) -> Option<&'static str> {
    let bare = |s: &str| s.replace('\u{fe0f}', "");
    let want = bare(emoji);
    CATALOG
        .iter()
        .flat_map(|(_, list)| list.iter())
        .find(|(e, _)| bare(e) == want)
        .map(|(_, words)| words.split('|').next().unwrap_or(words))
}

/// How well `words` ("name|keywords") match the lowercase query terms; lower is better.
fn rank(words: &str, terms: &[&str]) -> Option<u8> {
    let (name, extra) = words.split_once('|').unwrap_or((words, ""));
    let starts = |text: &str, t: &str| text.split(' ').any(|w| w.starts_with(t));
    let mut score = 0;
    for t in terms {
        // "red heart" is a heart before "heart eyes" is: the last word names the thing.
        let head = name.rsplit(' ').next().unwrap_or(name);
        score = score.max(if name == *t || head == *t {
            0
        } else if name.starts_with(t) {
            1
        } else if starts(name, t) {
            2
        } else if starts(extra, t) {
            3
        } else {
            return None;
        });
    }
    Some(score)
}

/// The grid for `query`: recents (or the frequent set) then the categories, or one ranked block of
/// matches. Pasting an emoji offers exactly that one.
pub(super) fn sections(query: &str, recent: &[SharedString]) -> Vec<Section> {
    let q = query.trim().to_lowercase();
    let terms: Vec<&str> = q.split_whitespace().collect();
    if terms.is_empty() {
        let first = if recent.is_empty() {
            Section {
                title: i18n::t(i18n::MAC_UI_FREQUENTLY_USED),
                emoji: FREQUENT.iter().map(|e| SharedString::from(*e)).collect(),
            }
        } else {
            Section {
                title: i18n::t(i18n::MAC_UI_RECENT),
                emoji: recent.to_vec(),
            }
        };
        let rest = CATALOG.iter().map(|(title, list)| Section {
            title: i18n::t(*title),
            emoji: list.iter().map(|(e, _)| SharedString::from(*e)).collect(),
        });
        return std::iter::once(first).chain(rest).collect();
    }
    let mut hits: Vec<(u8, &'static str)> = CATALOG
        .iter()
        .flat_map(|(_, list)| list.iter())
        .filter_map(|(e, words)| {
            if *e == q {
                return Some((0, *e));
            }
            rank(words, &terms).map(|r| (r, *e))
        })
        .collect();
    hits.sort_by_key(|(r, _)| *r); // stable: catalog order inside a rank
    if hits.is_empty() {
        return vec![];
    }
    vec![Section {
        title: i18n::t(i18n::MAC_UI_RESULTS),
        emoji: hits.into_iter().map(|(_, e)| e.into()).collect(),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(q: &str) -> Vec<String> {
        sections(q, &[])
            .into_iter()
            .flat_map(|s| s.emoji)
            .map(|e| e.to_string())
            .collect()
    }

    #[test]
    fn matches_names_before_keywords() {
        assert_eq!(found("thumbs up")[0], "👍");
        assert_eq!(found("rock")[0], "🚀", "name prefix");
        assert!(found("+1").contains(&"👍".to_string()));
        assert_eq!(found("HEART")[0], "❤️", "the thing itself leads");
        assert!(found("zzzz").is_empty());
    }

    #[test]
    fn empty_query_leads_with_recents_or_the_frequent_set() {
        assert_eq!(sections("", &[])[0].title, "Frequently used");
        let s = sections(" ", &["🐙".into()]);
        assert_eq!((s[0].title, s[0].emoji.len()), ("Recent", 1));
        assert!(s.len() > 4);
    }

    #[test]
    fn names_ignore_the_presentation_selector() {
        assert_eq!(emoji_name("❤"), Some("red heart"));
        assert_eq!(emoji_name("👍"), Some("thumbs up"));
        assert_eq!(emoji_name("x"), None);
    }

    #[test]
    fn the_catalog_has_no_duplicates() {
        let mut seen = std::collections::HashSet::new();
        for (e, words) in CATALOG.iter().flat_map(|(_, l)| l.iter()) {
            assert!(seen.insert(*e), "{e} listed twice");
            assert!(
                !words.is_empty() && words.to_lowercase() == *words,
                "{words}"
            );
        }
        assert!(FREQUENT.iter().all(|e| seen.contains(e)));
    }
}
