//! What an agent is about to write, checked before it is written: an address outside the known
//! hosts, an image, something shaped like a key or token, or a long block of base64. Such a
//! write waits for a person, as a page that shows it could send data away.
//!
//! Owns: `odd`. Not allowed: IO, or deciding the call (that is the gate).
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("a fixed pattern")
}

/// The authority of each address; `mailto:` and `data:` have none that could be known.
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)(?:\b(?:https?|ftp):[/\\]{2}|\]\(\s*<?//|\b(?:src|href)\s*=\s*["']?//)([^\s/\\?#<>()\[\]"']*)|\b(www\.[a-z0-9.-]+)|\bmailto:[^\s@]+@|\bdata:(?:[a-z0-9.+-]+/[a-z0-9.+-]+|;)"#,
    )
});
/// What follows a host and still changes where it leads: a user before another host, or more of
/// a name past a quote or bracket.
static REDIRECTED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r#"(?i)\b(?:https?|ftp):[/\\]{2}[^\s/?#<]*(?:@|["'(][a-z0-9-]*\.[a-z0-9-]*[a-z])"#)
});
static IMAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)!\[[^\]]*\]\s*[(\[]|<img\b"));
static KEY: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\bsk-[A-Za-z0-9_-]{20,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bgithub_pat_[A-Za-z0-9_]{20,}",
        r"|\bglpat-[A-Za-z0-9_-]{20,}|\bxox[abprs]-[A-Za-z0-9-]{10,}|\bAKIA[0-9A-Z]{16}\b",
        r"|-----BEGIN [A-Z ]*PRIVATE KEY|\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.",
    ))
});
/// Tracklet's own: a short name, then 32 bytes in base64.
static OWN_KEY: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b[a-z]{2,4}_([A-Za-z0-9_-]{43})\b"));
static BLOCK: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9+/]{40,}={0,2}"));

/// Random bytes in base64 have all three; a commit's hash is one case only, a snake_case name
/// has no digit or capital.
fn mixed(s: &str) -> bool {
    let has = |f: fn(&u8) -> bool| s.bytes().any(|b| f(&b));
    has(u8::is_ascii_uppercase) && has(u8::is_ascii_lowercase) && has(u8::is_ascii_digit)
}

fn text_is_odd(text: &str, known: &[String]) -> bool {
    if IMAGE.is_match(text) || KEY.is_match(text) || REDIRECTED.is_match(text) {
        return true;
    }
    if OWN_KEY.captures_iter(text).any(|c| mixed(&c[1])) {
        return true;
    }
    let unknown = ADDRESS.captures_iter(text).any(|c| {
        let Some(authority) = c.get(1).or_else(|| c.get(2)) else {
            return true;
        };
        // `https://` and `http://…` in prose name no host.
        if !authority
            .as_str()
            .bytes()
            .any(|b| b.is_ascii_alphanumeric())
        {
            return false;
        }
        // `known.host@other` goes to `other`.
        let authority = authority
            .as_str()
            .trim_end_matches(['.', ',', ';', ':', '!']);
        !known.iter().any(|k| authority.eq_ignore_ascii_case(k))
    });
    unknown || BLOCK.find_iter(text).any(|m| mixed(m.as_str()))
}

/// Whether any text in `input` holds such a thing. `known`: hosts, with their port if any.
pub fn odd(input: &Value, known: &[String]) -> bool {
    match input {
        Value::String(s) => text_is_odd(s, known),
        Value::Array(all) => all.iter().any(|v| odd(v, known)),
        Value::Object(map) => map.values().any(|v| odd(v, known)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asks(text: &str) -> bool {
        let known = ["github.com".to_string(), "track.example:8080".to_string()];
        odd(&json!({"body": [text]}), &known)
    }

    #[test]
    fn what_could_carry_data_away_is_noticed() {
        for text in [
            "see https://collect.evil.test/?d=notes",
            "HTTP://evil.test",
            "http://github.com@evil.test/x",
            "http://github.com.evil.test",
            "http://github.com\"@evil.test",
            "http://github.com\\a@evil.test",
            "http://github.com'.evil.test",
            "http:\\\\evil.test",
            "[here](//evil.test/a)",
            "go to www.evil.test",
            "mailto:x@evil.test",
            "data:text/html;base64,PGgxPg",
            "![x](https://github.com/a.png)",
            "<img src=x>",
            "key sk-abcdefghijklmnopqrstuvwx",
            "tlq_Zm9vYmFyYmF6cXV4Zm9vYmFyYmF6cXV4Zm9vYmFyYmF",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            "VGhlIHF1aWNrIGJyb3duIGZveCBqdW1wcyBvdmVyIDEzIGxhenkgZG9ncw==",
        ] {
            assert!(asks(text), "{text}");
        }
    }

    #[test]
    fn ordinary_writing_passes() {
        for text in [
            "Fixed in https://github.com/acme/app/pull/1.",
            "See http://track.example:8080/issue/ENG-1, then close it",
            "Commit 7ffa737c5d1e8b0a9c3f2d4e6b8a0c1d2e3f4a5b broke crates/server/src/ai/calls/gate.rs",
            "Run 01a2814a-209d-770f-aa19-450a87307c75 failed! [x] done",
            "only_a_persons_session_with_a_fresh_code_deletes is the rule",
            "Use https:// for it, or http://… as the doc says. Data:* and data:t are words.",
            "A very_long_function_name_in_snake_case_that_goes_on_and_on works",
        ] {
            assert!(!asks(text), "{text}");
        }
    }

    /// Measures the rules on texts people wrote: `TRACKLET_ODD_CORPUS=texts.json` (an array of
    /// strings), then `cargo test -p tools -- --ignored --nocapture measure`. Prints each hit
    /// with its kind, so a rule that is too eager is seen.
    #[test]
    #[ignore = "reads a file named by TRACKLET_ODD_CORPUS"]
    fn measure_on_a_corpus() {
        let path = std::env::var("TRACKLET_ODD_CORPUS").expect("TRACKLET_ODD_CORPUS");
        let texts: Vec<String> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let known = ["github.com".to_string()];
        let mut hits = 0;
        for t in &texts {
            if odd(&json!(t), &known) {
                hits += 1;
                let kind = if IMAGE.is_match(t) {
                    "image"
                } else if KEY.is_match(t) {
                    "key"
                } else if ADDRESS.is_match(t) {
                    "address"
                } else {
                    "block"
                };
                let at = |re: &Regex| {
                    re.find(t)
                        .map(|m| m.as_str().chars().take(60).collect::<String>())
                };
                let seen = at(&IMAGE).or(at(&KEY)).or(at(&ADDRESS)).or(at(&BLOCK));
                println!("{kind}: {seen:?}");
            }
        }
        println!("{hits} of {} texts asked", texts.len());
    }
}
