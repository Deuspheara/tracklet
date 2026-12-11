//! Reactions read from the pool: grouped per target for the chips, the tooltip sentence, the
//! viewer's recently used emoji and what a reaction notification says.
//! Owns: `ReactionGroup`, `group_reactions`, `reaction_sentence`, `recent_emoji`,
//! `ReactionNews`, `reaction_news`.
//! Not allowed: gpui, mutations.
use crate::i18n;
use model::*;
use std::collections::HashMap;
use sync_client::Pool;
use uuid::Uuid;

/// How many recently used emoji the picker offers (two grid rows).
pub const RECENT_EMOJI: usize = 16;

/// Everyone who reacted to one target with one emoji.
#[derive(Clone, Debug, PartialEq)]
pub struct ReactionGroup {
    pub emoji: String,
    /// Reacting users, first one first.
    pub users: Vec<Uuid>,
    /// The viewer is one of them.
    pub mine: bool,
}

/// The reaction `rows` of one issue by target (`None` = the issue itself, else a comment), each
/// target's groups in the order the emoji first appeared there.
pub fn group_reactions<'a>(
    rows: impl Iterator<Item = &'a Row>,
    me: Uuid,
) -> HashMap<Option<Uuid>, Vec<ReactionGroup>> {
    let mut rows: Vec<&Row> = rows.collect();
    rows.sort_by_key(|r| (r.int("created_at"), r.id));
    let mut out: HashMap<Option<Uuid>, Vec<ReactionGroup>> = HashMap::new();
    for r in rows {
        let (Some(user), emoji) = (r.id_field("user_id"), r.str("emoji")) else {
            continue;
        };
        let groups = out.entry(r.id_field("comment_id")).or_default();
        let at = match groups.iter().position(|g| same_emoji(&g.emoji, emoji)) {
            Some(i) => i,
            None => {
                groups.push(ReactionGroup {
                    emoji: emoji.to_string(),
                    users: vec![],
                    mine: false,
                });
                groups.len() - 1
            }
        };
        groups[at].users.push(user);
        groups[at].mine |= user == me;
    }
    out
}

/// Tooltip of a chip: "You, Bob and Carol reacted with thumbs up". `others` are the names of
/// everyone but the viewer.
pub fn reaction_sentence(mine: bool, others: &[String], what: &str) -> String {
    const SHOWN: usize = 8;
    let mut who: Vec<String> = mine
        .then(|| i18n::t(i18n::MAC_DATA_YOU).to_string())
        .into_iter()
        .collect();
    who.extend(others.iter().take(SHOWN).cloned());
    let hidden = others.len().saturating_sub(SHOWN);
    if hidden > 0 {
        who.push(others_count(hidden));
    }
    let list = match who.split_last() {
        None => i18n::t(i18n::MAC_DATA_SOMEONE).to_string(),
        Some((one, [])) => one.clone(),
        Some((last, head)) => and_last(head, last),
    };
    let said = i18n::t(i18n::MAC_DATA_REACTED);
    i18n::fill(&i18n::fill(said, "what", what), "who", list)
}

/// The viewer's emoji, most recent first: the ones picked in this session (`picked`, which
/// survive removing the reaction), then those of their reactions in the pool.
pub fn recent_emoji<'a>(
    picked: &[String],
    rows: impl Iterator<Item = &'a Row>,
    me: Uuid,
) -> Vec<String> {
    let mut mine: Vec<&Row> = rows.filter(|r| r.id_field("user_id") == Some(me)).collect();
    mine.sort_by_key(|r| (std::cmp::Reverse(r.int("created_at")), r.id));
    let mut out: Vec<String> = vec![];
    for e in picked
        .iter()
        .map(String::as_str)
        .chain(mine.iter().map(|r| r.str("emoji")))
    {
        if out.len() < RECENT_EMOJI && !out.iter().any(|o| same_emoji(o, e)) {
            out.push(e.to_string());
        }
    }
    out
}

/// Most emoji and names a notification line spells out.
const NEWS_EMOJI: usize = 3;
const NEWS_NAMES: usize = 2;

/// What a reaction notification is about, as far as the loaded rows tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReactionNews {
    /// The comment reacted to; `None` for the issue, or while the comment is not loaded.
    pub comment: Option<Uuid>,
    /// The reactions are on a comment (known even while it is not loaded).
    pub on_comment: bool,
    /// Who reacted, the reader left out, latest first; the named actor leads.
    pub users: Vec<Uuid>,
    /// The emoji they used, latest first.
    pub emoji: Vec<String>,
}

/// Read notification `row` of `me` against the pool. The notification's id names its target
/// (`reaction_notification_id`), so no row has to.
pub fn reaction_news(pool: &Pool, me: Uuid, row: &Row) -> Option<ReactionNews> {
    if row.int("kind") != NOTIFICATION_REACTION {
        return None;
    }
    let issue = row.id_field("issue_id")?;
    let on_comment = row.id != reaction_notification_id(me, issue, None);
    let comment = pool
        .by_index(ModelKind::Comment, "issue_id", issue)
        .map(|c| c.id)
        .find(|c| row.id == reaction_notification_id(me, issue, Some(*c)));
    let mut news = ReactionNews {
        comment,
        on_comment,
        users: row.id_field("actor_id").into_iter().collect(),
        emoji: vec![],
    };
    if on_comment && comment.is_none() {
        return Some(news);
    }
    let mut rows: Vec<&Row> = pool
        .by_index(ModelKind::Reaction, "issue_id", issue)
        .filter(|r| r.id_field("comment_id") == comment)
        .filter(|r| r.id_field("user_id") != Some(me))
        .collect();
    rows.sort_by_key(|r| (std::cmp::Reverse(r.int("created_at")), r.id));
    for r in rows {
        if let Some(u) = r.id_field("user_id")
            && !news.users.contains(&u)
        {
            news.users.push(u);
        }
        let emoji = r.str("emoji");
        if !news.emoji.iter().any(|e| same_emoji(e, emoji)) {
            news.emoji.push(emoji.to_string());
        }
    }
    Some(news)
}

impl ReactionNews {
    /// "Ada, Bob and 2 others reacted 👍 🎉 to your comment". `name` words one user.
    pub fn headline(&self, name: impl Fn(Uuid) -> String) -> String {
        let mut who: Vec<String> = self
            .users
            .iter()
            .take(NEWS_NAMES)
            .map(|u| name(*u))
            .collect();
        let hidden = self.users.len().saturating_sub(NEWS_NAMES);
        if hidden > 0 {
            who.push(others_count(hidden));
        }
        let who = match who.split_last() {
            None => i18n::t(i18n::MAC_DATA_SOMEONE).to_string(),
            Some((one, [])) => one.clone(),
            Some((last, head)) => and_last(head, last),
        };
        let emoji: String = self
            .emoji
            .iter()
            .take(NEWS_EMOJI)
            .map(|e| format!("{e} "))
            .collect();
        let target = if self.on_comment { "comment" } else { "issue" };
        format!("{who} reacted {emoji}to your {target}")
    }
}

/// "1 other", "3 others".
fn others_count(hidden: usize) -> String {
    match hidden {
        1 => i18n::t(i18n::MAC_DATA_OTHER_ONE).to_string(),
        n => i18n::fill(i18n::t(i18n::MAC_DATA_OTHER_MANY), "count", n),
    }
}

/// "Bob, Cy and Dee".
fn and_last(head: &[String], last: &str) -> String {
    let said = i18n::t(i18n::MAC_DATA_AND_LAST);
    i18n::fill(&i18n::fill(said, "rest", head.join(", ")), "last", last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn row(user: u128, comment: Option<u128>, emoji: &str, at: i64) -> Row {
        let comment = comment.map(u);
        Row::from_entity(&Reaction {
            id: reaction_id(u(user), u(100), comment, emoji),
            team_id: u(101),
            issue_id: u(100),
            comment_id: comment,
            user_id: u(user),
            emoji: emoji.into(),
            created_at: at,
        })
    }

    #[test]
    fn groups_per_target_in_first_use_order() {
        assert_eq!(Reaction::META.kind, ModelKind::Reaction);
        let rows = [
            row(2, None, "🎉", 5),
            row(1, None, "👍", 3),
            row(2, None, "👍", 9),
            row(2, Some(7), "👍", 1),
        ];
        let g = group_reactions(rows.iter(), u(1));
        let issue = &g[&None];
        assert_eq!(
            issue.iter().map(|g| g.emoji.as_str()).collect::<Vec<_>>(),
            ["👍", "🎉"]
        );
        assert_eq!(issue[0].users, vec![u(1), u(2)]);
        assert!(issue[0].mine && !issue[1].mine);
        assert_eq!(g[&Some(u(7))].len(), 1);
        assert!(!g[&Some(u(7))][0].mine);
    }

    #[test]
    fn sentences_name_everyone_up_to_a_limit() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            reaction_sentence(true, &[], "eyes"),
            "You reacted with eyes"
        );
        assert_eq!(
            reaction_sentence(true, &n(&["Bob", "Cy"]), "eyes"),
            "You, Bob and Cy reacted with eyes"
        );
        assert_eq!(
            reaction_sentence(false, &n(&["Bob"]), "eyes"),
            "Bob reacted with eyes"
        );
        let many: Vec<String> = (0..11).map(|i| format!("u{i}")).collect();
        assert!(reaction_sentence(false, &many, "x").contains("u7 and 3 others"));
    }

    #[test]
    fn notification_lines_name_the_latest_reactors_and_the_target() {
        let name = |id: Uuid| format!("u{}", id.as_u128());
        let mut news = ReactionNews {
            users: vec![u(2)],
            emoji: vec!["👍".into()],
            ..Default::default()
        };
        assert_eq!(news.headline(name), "u2 reacted 👍 to your issue");
        news.users = vec![u(2), u(3), u(4), u(5)];
        news.on_comment = true;
        news.emoji = ["👍", "🎉", "👀", "🚀"].map(String::from).to_vec();
        assert_eq!(
            news.headline(name),
            "u2, u3 and 2 others reacted 👍 🎉 👀 to your comment"
        );
        news.emoji.clear();
        news.users.truncate(2);
        assert_eq!(news.headline(name), "u2 and u3 reacted to your comment");
    }

    #[test]
    fn recents_lead_with_this_session_and_do_not_repeat() {
        let rows = [
            row(1, None, "👀", 1),
            row(1, Some(7), "🎉", 9),
            row(1, None, "🎉", 2),
            row(2, None, "🚀", 99),
        ];
        assert_eq!(
            recent_emoji(&["❤️".into(), "👀".into()], rows.iter(), u(1)),
            ["❤️", "👀", "🎉"]
        );
    }
}
