//! Emoji reactions: the deterministic row id and the rules for the emoji text.
//!
//! Owns: `reaction_id`, `reaction_notification_id`, `valid_emoji`, `same_emoji`, `MAX_EMOJI_CHARS`.
//! Invariant: the id depends on (author, target, emoji) only, with the presentation selector
//! U+FE0F ignored, so "the same reaction" has one row on every client and the server.
use crate::meta::NS;
use crate::value::{Fields, Value};
use uuid::Uuid;

/// Longest emoji sequence accepted (ZWJ families with skin tones and tag flags fit).
pub const MAX_EMOJI_CHARS: usize = 16;

const VARIATION_SELECTOR: char = '\u{fe0f}';

fn key(emoji: &str) -> String {
    emoji.chars().filter(|c| *c != VARIATION_SELECTOR).collect()
}

/// Whether two emoji strings are the same reaction.
pub fn same_emoji(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

/// Id of the reaction `emoji` of `user` on a comment, or on the issue when `comment` is `None`.
pub fn reaction_id(user: Uuid, issue: Uuid, comment: Option<Uuid>, emoji: &str) -> Uuid {
    let (kind, target) = match comment {
        Some(c) => ("comment", c),
        None => ("issue", issue),
    };
    let name = format!("reaction:{user}:{kind}:{target}:{}", key(emoji));
    Uuid::new_v5(&NS, name.as_bytes())
}

/// Id of the one notification `recipient` has about reactions on comment `comment`, or on the
/// issue itself: further reactions update that row.
pub fn reaction_notification_id(recipient: Uuid, issue: Uuid, comment: Option<Uuid>) -> Uuid {
    let (kind, target) = match comment {
        Some(c) => ("comment", c),
        None => ("issue", issue),
    };
    let name = format!("reaction_notification:{recipient}:{kind}:{target}");
    Uuid::new_v5(&NS, name.as_bytes())
}

/// Characters an emoji sequence may be made of (symbol blocks, pictographs, joiners, tags).
fn emoji_part(c: char) -> bool {
    matches!(u32::from(c),
        0xa9 | 0xae | 0x200d | 0x203c | 0x2049 | 0x20e3 | 0x2122 | 0x2139 | 0x2194..=0x21aa
        | 0x2300..=0x23ff | 0x24c2 | 0x25a0..=0x27bf | 0x2900..=0x2bff | 0x3030 | 0x303d
        | 0x3297 | 0x3299 | 0xfe0f | 0x1f000..=0x1faff | 0xe0020..=0xe007f)
}

/// One emoji (possibly a multi-codepoint sequence), never plain text.
pub fn valid_emoji(s: &str) -> bool {
    let n = s.chars().count();
    // Keycaps ("1" + U+FE0F + U+20E3) are the only sequences holding ASCII.
    let keycap = s.ends_with('\u{20e3}');
    n > 0
        && n <= MAX_EMOJI_CHARS
        && !s.is_ascii()
        && !s
            .chars()
            .all(|c| matches!(c, '\u{200d}' | VARIATION_SELECTOR))
        && s.chars()
            .all(|c| emoji_part(c) || (keycap && matches!(c, '0'..='9' | '#' | '*')))
}

/// Whether the insert `fields` of a reaction carry the id their other fields imply.
pub(crate) fn has_canonical_id(fields: &Fields) -> bool {
    let id = |f: &str| fields.get(f).and_then(Value::as_id);
    let (Some(own), Some(user), Some(issue), Some(emoji)) = (
        id("id"),
        id("user_id"),
        id("issue_id"),
        fields.get("emoji").and_then(Value::as_str),
    ) else {
        return false;
    };
    own == reaction_id(user, issue, id("comment_id"), emoji)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Reaction;
    use crate::meta::{Entity, ModelKind};
    use crate::row::{Row, groups_for};
    use crate::validate::validate_fields;

    fn u(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn id_is_stable_per_author_target_and_emoji() {
        let base = reaction_id(u(1), u(2), None, "👍");
        assert_eq!(base, reaction_id(u(1), u(2), None, "👍"));
        assert_ne!(base, reaction_id(u(9), u(2), None, "👍"));
        assert_ne!(base, reaction_id(u(1), u(9), None, "👍"));
        assert_ne!(base, reaction_id(u(1), u(2), Some(u(3)), "👍"));
        assert_ne!(base, reaction_id(u(1), u(2), None, "👎"));
        assert_eq!(
            reaction_id(u(1), u(2), None, "❤️"),
            reaction_id(u(1), u(2), None, "❤"),
            "the presentation selector does not make a second reaction"
        );
        assert!(same_emoji("❤️", "❤"));
    }

    #[test]
    fn only_single_emoji_sequences_are_accepted() {
        for ok in [
            "👍",
            "❤️",
            "✅",
            "🎉",
            "👩‍👩‍👧‍👦",
            "👍🏽",
            "🇫🇷",
            "1️⃣",
            "#️⃣",
            "©",
            "⭐",
        ] {
            assert!(valid_emoji(ok), "{ok}");
        }
        for bad in [
            "", "a", "ok", "👍 ", "👍a", "é", "漢", "1", "#", "\u{200d}", "\u{fe0f}",
        ] {
            assert!(!valid_emoji(bad), "{bad:?}");
        }
        assert!(!valid_emoji(&"👍".repeat(MAX_EMOJI_CHARS + 1)));
    }

    #[test]
    fn rows_validate_and_follow_the_team_group() {
        let r = Reaction {
            id: reaction_id(u(1), u(2), Some(u(3)), "🎉"),
            team_id: u(4),
            issue_id: u(2),
            comment_id: Some(u(3)),
            user_id: u(1),
            emoji: "🎉".into(),
            created_at: 0,
        };
        let row = Row::from_entity(&r);
        assert_eq!(row.to_entity::<Reaction>(), Some(r.clone()));
        assert_eq!(
            groups_for(ModelKind::Reaction, u(5), r.id, &row.fields),
            vec![u(4)]
        );
        validate_fields(ModelKind::Reaction, &r.to_fields(), true).unwrap();
        let mut forged = r.to_fields();
        forged.insert("id".into(), Value::Id(u(77)));
        assert!(validate_fields(ModelKind::Reaction, &forged, true).is_err());
        let mut text = r.to_fields();
        text.insert("emoji".into(), Value::Str("lol".into()));
        assert!(validate_fields(ModelKind::Reaction, &text, true).is_err());
    }
}
