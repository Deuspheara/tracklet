//! IPv6 addresses in the text of a report, written in full or shortened (`::`).
use regex::{Captures, Regex};
use std::sync::LazyLock;

static FULL: LazyLock<Regex> =
    LazyLock::new(|| super::re(r"\b(?:[0-9A-Fa-f]{1,4}:){3,7}[0-9A-Fa-f]{1,4}\b"));
/// A run of letters, digits and colons: where a shortened address is looked for.
static COLONS: LazyLock<Regex> = LazyLock::new(|| super::re(r"[0-9A-Za-z_]*:[0-9A-Za-z_:]*"));

pub(super) fn mask(text: &str) -> String {
    let t = COLONS.replace_all(text, |c: &Captures| shortened(&c[0]));
    FULL.replace_all(&t, "[ip]").into_owned()
}

/// `run` with a shortened address in it masked. One without a digit is left: it reads as a path
/// in code (`Add::add`).
fn shortened(run: &str) -> String {
    // Words before it (`peer:`), and a colon after it that ends the phrase.
    let mut from = 0;
    while let Some((word, _)) = run[from..].split_once(':')
        && !word.chars().all(|c| c.is_ascii_hexdigit())
    {
        from += word.len() + 1;
    }
    let mut to = run.len();
    if run.ends_with(':') && !run.ends_with("::") {
        to -= 1;
    }
    let address = run.get(from..to).unwrap_or_default();
    if address.contains("::")
        && address.parse::<std::net::Ipv6Addr>().is_ok()
        && address.chars().any(|c| c.is_ascii_digit())
    {
        format!("{}[ip]{}", &run[..from], &run[to..])
    } else {
        run.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::super::mask;

    #[test]
    fn mask_hides_shortened_ipv6_addresses_and_keeps_paths() {
        for address in [
            "2001:db8::1",
            "fe80::a1b2:3",
            "::1",
            "1:2:3:4::5",
            "2001:db8:1::",
            "::ffff:192.0.2.7",
        ] {
            let said = mask(&format!("from {address} refused, [{address}]:443"));
            assert!(!said.contains(address), "{said}");
            assert!(said.contains("[ip]"), "{said}");
        }
        assert_eq!(mask("peer 2001:db8::1: reset"), "peer [ip]: reset");
        assert_eq!(mask("peer:::1 reset"), "peer:[ip] reset");
        for kept in [
            "std::io::Error at src/x.rs:12:5",
            "Add::add at 12:30:45",
            "db::cafe",
        ] {
            assert_eq!(mask(kept), kept);
        }
    }
}
