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
        r#"(?i)(?:\b(?:https?|ftp):[/\\]{2}|\]\(\s*<?//|\b(?:src|href)\s*=\s*["']?//)([^\s/\\?#<>()\[\]"']*)|\b(www\.[a-z0-9.-]+)|\b(?:mailto|data):\S"#,
    )
});
static IMAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)!\[[^\]]*\]\s*[(\[]|<img\b"));
static KEY: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\bsk-[A-Za-z0-9_-]{20,}|\bgh[pousr]_[A-Za-z0-9]{20,}|\bgithub_pat_[A-Za-z0-9_]{20,}",
        r"|\bglpat-[A-Za-z0-9_-]{20,}|\bxox[abprs]-[A-Za-z0-9-]{10,}|\bAKIA[0-9A-Z]{16}\b",
        r"|-----BEGIN [A-Z ]*PRIVATE KEY|\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.",
        // Tracklet's own: a short name, then 32 bytes in base64.
        r"|\b[a-z]{2,4}_[A-Za-z0-9_-]{43}\b",
    ))
});
static BLOCK: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9+/]{40,}={0,2}"));

fn text_is_odd(text: &str, known: &[String]) -> bool {
    if IMAGE.is_match(text) || KEY.is_match(text) {
        return true;
    }
    let unknown = ADDRESS.captures_iter(text).any(|c| {
        let Some(authority) = c.get(1).or_else(|| c.get(2)) else {
            return true;
        };
        // `known.host@other` goes to `other`.
        let authority = authority
            .as_str()
            .trim_end_matches(['.', ',', ';', ':', '!']);
        !known.iter().any(|k| authority.eq_ignore_ascii_case(k))
    });
    // A commit's hash is one case only; base64 of anything long has all three.
    unknown
        || BLOCK.find_iter(text).any(|m| {
            let has = |f: fn(&u8) -> bool| m.as_str().bytes().any(|b| f(&b));
            has(u8::is_ascii_uppercase) && has(u8::is_ascii_lowercase) && has(u8::is_ascii_digit)
        })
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
            "http:\\\\evil.test",
            "[here](//evil.test/a)",
            "go to www.evil.test",
            "mailto:x@evil.test",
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
            "A very_long_function_name_in_snake_case_that_goes_on_and_on works",
        ] {
            assert!(!asks(text), "{text}");
        }
    }
}
