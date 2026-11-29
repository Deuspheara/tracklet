//! Which issues a branch name, a pull request or a commit message is about.
//!
//! Owns: `IssueKey`, `Mentions`, `identifiers`, `magic_mentions`, `pull_mentions`. An identifier
//! is `KEY-NUMBER` of a known team key, in any case. A branch name or a pull request title names an
//! issue by itself; a description or a commit message only after a magic word: a closing one
//! (`fixes ENG-1, ENG-2 and ENG-3`) lets a merge complete the issue, a linking one
//! (`part of ENG-1`) never does.
//! Not allowed: IO. All input is untrusted text.
use std::collections::{BTreeMap, HashSet};

/// A team key (upper case) and an issue number.
pub type IssueKey = (String, i64);
/// The issues a text is about, and whether merging may complete each.
pub type Mentions = BTreeMap<IssueKey, bool>;

/// Most issues one delivery acts on.
pub const MAX_MENTIONS: usize = 20;
/// Only this much of a description or message is read.
const MAX_TEXT: usize = 65_536;

const CLOSING: &[&str] = &[
    "close",
    "closes",
    "closed",
    "closing",
    "fix",
    "fixes",
    "fixed",
    "fixing",
    "resolve",
    "resolves",
    "resolved",
    "resolving",
    "complete",
    "completes",
    "completed",
    "completing",
];
const LINKING: &[&str] = &["ref", "refs", "references", "toward", "towards"];
const LINKING_PAIRS: &[(&str, &str)] = &[
    ("part", "of"),
    ("related", "to"),
    ("relates", "to"),
    ("contributes", "to"),
];

/// Every `KEY-NUMBER` of a known team in `text`, with the byte where each starts.
pub fn identifiers(text: &str, keys: &HashSet<String>) -> Vec<(usize, IssueKey)> {
    let b = text.as_bytes();
    let mut out = vec![];
    for (dash, _) in text.match_indices('-') {
        let start = b[..dash]
            .iter()
            .rposition(|c| !c.is_ascii_alphanumeric())
            .map_or(0, |i| i + 1);
        let digits = b[dash + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        let end = dash + 1 + digits;
        if start == dash
            || !(1..=9).contains(&digits)
            || b.get(end).is_some_and(u8::is_ascii_alphanumeric)
        {
            continue;
        }
        let key = text[start..dash].to_ascii_uppercase();
        let Ok(number) = text[dash + 1..end].parse::<i64>() else {
            continue;
        };
        if number > 0 && keys.contains(&key) {
            out.push((start, (key, number)));
        }
    }
    out
}

/// `text` without the parts a pull request description does not say out loud: HTML comments
/// (templates are full of `<!-- Fixes ENG-123 -->`), fenced code, inline code and quotes.
fn spoken(text: &str) -> String {
    let mut cut = text;
    if let Some((at, _)) = cut.char_indices().nth(MAX_TEXT) {
        cut = &cut[..at];
    }
    let mut plain = String::with_capacity(cut.len());
    while let Some(open) = cut.find("<!--") {
        plain.push_str(&cut[..open]);
        plain.push(' ');
        cut = cut[open + 4..]
            .find("-->")
            .map_or("", |close| &cut[open + 4 + close + 3..]);
    }
    plain.push_str(cut);
    let mut fence: Option<&str> = None;
    let mut out = String::with_capacity(plain.len());
    for line in plain.lines() {
        let t = line.trim_start();
        match fence {
            Some(f) => {
                if t.starts_with(f) {
                    fence = None;
                }
            }
            None if t.starts_with("```") => fence = Some("```"),
            None if t.starts_with("~~~") => fence = Some("~~~"),
            None if t.starts_with('>') => {}
            // Text between backticks is code: keep the even pieces.
            None => out.extend(line.split('`').step_by(2).flat_map(|s| [s, " "])),
        }
        out.push('\n');
    }
    out
}

/// A word without the punctuation around it, lower case.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// The issues one word of a list stands for: an identifier, a markdown link or an issue address.
/// `None` when it is something else, which ends the list.
fn listed(word: &str, keys: &HashSet<String>) -> Option<Vec<IssueKey>> {
    // Of a markdown link only the label speaks.
    let word = match word.split_once("](") {
        Some((label, _)) if label.starts_with('[') => label,
        _ => word,
    };
    let found = identifiers(word, keys);
    if found.is_empty() {
        return None;
    }
    if word.contains("://") {
        let issue = found
            .into_iter()
            .filter(|(at, _)| word[..*at].ends_with("/issue/"));
        let keys: Vec<IssueKey> = issue.map(|(_, k)| k).collect();
        return (!keys.is_empty()).then_some(keys);
    }
    // Nothing but identifiers and punctuation.
    let mut rest = word.to_ascii_uppercase();
    for (_, (key, number)) in &found {
        rest = rest.replacen(&format!("{key}-{number}"), "", 1);
    }
    rest.chars()
        .all(|c| !c.is_alphanumeric())
        .then(|| found.into_iter().map(|(_, k)| k).collect())
}

fn add(out: &mut Mentions, key: IssueKey, closing: bool) {
    *out.entry(key).or_insert(false) |= closing;
}

/// The issues named after a magic word in a description or a commit message.
pub fn magic_mentions(text: &str, keys: &HashSet<String>) -> Mentions {
    let mut out = Mentions::new();
    // The magic word whose list is being read, and whether it has an issue yet.
    let mut open: Option<(bool, bool)> = None;
    for line in spoken(text).lines() {
        let words: Vec<&str> = line
            .split([' ', '\t', ','])
            .filter(|w| !w.is_empty())
            .collect();
        // A list continues on the next line only as bullets, or right after the magic word.
        let bullet = matches!(words.first(), Some(&"-" | &"*" | &"+"));
        if open.is_some_and(|(_, any)| any && !bullet) || words.is_empty() {
            open = open.filter(|(_, any)| !any);
        }
        let mut previous = String::new();
        let mut i = 0;
        while i < words.len() {
            let head = words[i].split_once(':').map_or(words[i], |(head, _)| head);
            let word = bare(head);
            let next = words.get(i + 1).map(|w| bare(w)).unwrap_or_default();
            let pair = LINKING_PAIRS.iter().any(|(a, b)| word == *a && next == *b);
            if pair || CLOSING.contains(&word.as_str()) || LINKING.contains(&word.as_str()) {
                let negated = ["not", "never"].contains(&previous.as_str())
                    || previous.ends_with("n't")
                    || previous.ends_with("n\u{2019}t");
                let closing = !pair && !negated && CLOSING.contains(&word.as_str());
                open = Some((closing, false));
                // `fixes:ENG-1` is one word.
                if let Some((_, tail)) = words[i].split_once(':')
                    && let Some(found) = listed(tail, keys)
                {
                    found.into_iter().for_each(|k| add(&mut out, k, closing));
                    open = Some((closing, true));
                }
                i += if pair { 2 } else { 1 };
                previous = word;
                continue;
            }
            if let Some((closing, _)) = open {
                if let Some(found) = listed(words[i], keys) {
                    found.into_iter().for_each(|k| add(&mut out, k, closing));
                    open = Some((closing, true));
                } else if !(word.is_empty() || word == "and") {
                    // Any other word ends the list; `fixes the bug` names nothing.
                    open = None;
                }
            }
            previous = word;
            i += 1;
        }
    }
    out
}

/// The issues a pull request is about, from its branch, title and description. What a magic word
/// says wins over what the branch or the title imply.
pub fn pull_mentions(branch: &str, title: &str, body: &str, keys: &HashSet<String>) -> Mentions {
    let mut said = magic_mentions(title, keys);
    for (k, closing) in magic_mentions(body, keys) {
        add(&mut said, k, closing);
    }
    let mut out = Mentions::new();
    let implied = identifiers(branch, keys)
        .into_iter()
        .chain(identifiers(title, keys));
    for (_, k) in implied {
        out.insert(k, true);
    }
    out.extend(said);
    limit(out)
}

/// The issues a branch name is about.
pub fn branch_mentions(branch: &str, keys: &HashSet<String>) -> Mentions {
    limit(
        identifiers(branch, keys)
            .into_iter()
            .map(|(_, k)| (k, true))
            .collect(),
    )
}

/// The first [`MAX_MENTIONS`] issues.
pub fn limit(m: Mentions) -> Mentions {
    m.into_iter().take(MAX_MENTIONS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> HashSet<String> {
        ["ENG", "TRK", "A1"].iter().map(|s| s.to_string()).collect()
    }

    fn names(m: &Mentions) -> Vec<(String, bool)> {
        m.iter()
            .map(|((k, n), c)| (format!("{k}-{n}"), *c))
            .collect()
    }

    fn found(text: &str) -> Vec<(String, bool)> {
        names(&magic_mentions(text, &keys()))
    }

    fn pair(id: &str, closing: bool) -> (String, bool) {
        (id.to_string(), closing)
    }

    #[test]
    fn identifiers_are_known_keys_standing_alone() {
        let ids = |t: &str| -> Vec<String> {
            identifiers(t, &keys())
                .into_iter()
                .map(|(_, (k, n))| format!("{k}-{n}"))
                .collect()
        };
        assert_eq!(ids("ada/trk-41-github-link"), ["TRK-41"]);
        assert_eq!(ids("fix-eng-2_and-A1-7"), ["ENG-2", "A1-7"]);
        assert_eq!(ids("[Eng-3] é ENG-4."), ["ENG-3", "ENG-4"]);
        assert!(ids("UTF-8 SHA-256 XENG-1 ENG-1a ENG- -1 ENG-0 ENG-1234567890").is_empty());
    }

    #[test]
    fn a_description_names_issues_only_after_a_magic_word() {
        assert!(found("See ENG-1, which broke ENG-2").is_empty());
        assert_eq!(found("Fixes ENG-1."), [pair("ENG-1", true)]);
        assert_eq!(
            found("closes: ENG-1, ENG-2 and TRK-3 then ENG-9"),
            [
                pair("ENG-1", true),
                pair("ENG-2", true),
                pair("TRK-3", true)
            ]
        );
        assert_eq!(found("RESOLVES:eng-4"), [pair("ENG-4", true)]);
        assert_eq!(found("(fix ENG-5)"), [pair("ENG-5", true)]);
        assert_eq!(found("Part of ENG-6"), [pair("ENG-6", false)]);
        assert_eq!(
            found("Related to ENG-6; ref TRK-1"),
            [pair("ENG-6", false), pair("TRK-1", false)]
        );
        assert_eq!(found("This does not fix ENG-7"), [pair("ENG-7", false)]);
        assert!(found("fixes the crash seen in ENG-8").is_empty());
        assert!(found("prefix ENG-8").is_empty());
    }

    #[test]
    fn lists_may_be_bulleted_but_a_new_paragraph_ends_them() {
        assert_eq!(
            found("Fixes:\n- ENG-1\n- ENG-2\n\nENG-3 is next"),
            [pair("ENG-1", true), pair("ENG-2", true)]
        );
        assert_eq!(found("Fixes ENG-1\nENG-2 stays"), [pair("ENG-1", true)]);
        assert_eq!(found("Closes\nENG-4"), [pair("ENG-4", true)]);
    }

    #[test]
    fn links_to_the_issue_count_and_other_addresses_do_not() {
        assert_eq!(
            found("Fixes https://tracklet.app/acme/issue/ENG-1"),
            [pair("ENG-1", true)]
        );
        assert_eq!(
            found("Fixes [ENG-2](https://x.test/y)"),
            [pair("ENG-2", true)]
        );
        assert!(found("Fixes https://x.test/builds/ENG-3").is_empty());
    }

    #[test]
    fn comments_code_and_quotes_say_nothing() {
        assert!(found("<!-- Fixes ENG-1 -->").is_empty());
        assert!(found("<!-- unterminated Fixes ENG-1").is_empty());
        assert!(found("```\nfixes ENG-2\n```").is_empty());
        assert!(found("Type `fixes ENG-3` to close").is_empty());
        assert!(found("> fixes ENG-4").is_empty());
        assert_eq!(
            found("<!-- x -->\nfixes ENG-5\n~~~\nfixes ENG-6\n~~~"),
            [pair("ENG-5", true)]
        );
    }

    #[test]
    fn a_pull_request_closes_what_its_branch_and_title_name_unless_it_says_otherwise() {
        let m = pull_mentions(
            "ada/eng-1-x",
            "ENG-2: tidy",
            "Part of ENG-1. Mentions ENG-3. Fixes TRK-4",
            &keys(),
        );
        assert_eq!(
            names(&m),
            [
                pair("ENG-1", false),
                pair("ENG-2", true),
                pair("TRK-4", true)
            ]
        );
        let m = pull_mentions("main", "Part of ENG-5", "", &keys());
        assert_eq!(names(&m), [pair("ENG-5", false)]);
    }

    #[test]
    fn hostile_input_stays_bounded() {
        let many: String = (1..500).map(|n| format!("ENG-{n} ")).collect();
        assert_eq!(pull_mentions("x", &many, "", &keys()).len(), MAX_MENTIONS);
        let long = "é".repeat(200_000) + " fixes ENG-1";
        assert!(found(&long).is_empty());
        found(&"-".repeat(100_000));
        found(&"<!--".repeat(30_000));
    }
}
