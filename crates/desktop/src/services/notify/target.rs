//! What a clicked system notification opens, carried inside the notification's tag so that it
//! survives an app restart; and which comment a notification is about.
//!
//! Owns: `NotificationTarget` (tag format `trk1:<workspace>:<notification>:<issue|->`),
//! `CommentCandidate`, `comment_for`. Pure.
//! Not allowed: I/O, state access.
use uuid::Uuid;

const PREFIX: &str = "trk1";

/// Server clocks and client clocks differ: a comment may carry a time slightly after the
/// notification it caused.
const CLOCK_SKEW_MS: i64 = 60_000;

/// Where a notification leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotificationTarget {
    pub workspace: Uuid,
    /// The (first) Notification row behind the banner.
    pub notification: Uuid,
    /// The issue to open; `None` opens the inbox (a burst about several issues).
    pub issue: Option<Uuid>,
}

impl NotificationTarget {
    /// The system notification identifier.
    pub fn to_tag(self) -> String {
        let issue = self.issue.map_or("-".to_string(), |i| i.to_string());
        format!("{PREFIX}:{}:{}:{issue}", self.workspace, self.notification)
    }

    /// Strict inverse of `to_tag`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let mut p = tag.split(':');
        if p.next()? != PREFIX {
            return None;
        }
        let workspace = Uuid::parse_str(p.next()?).ok()?;
        let notification = Uuid::parse_str(p.next()?).ok()?;
        let issue = match p.next()? {
            "-" => None,
            s => Some(Uuid::parse_str(s).ok()?),
        };
        p.next().is_none().then_some(Self {
            workspace,
            notification,
            issue,
        })
    }
}

/// A comment of the notification's issue, reduced to what matching needs.
#[derive(Clone, Copy, Debug)]
pub struct CommentCandidate {
    pub id: Uuid,
    pub author: Uuid,
    pub created_at: i64,
    pub mentions_me: bool,
}

/// The comment behind a notification. Notification rows do not name one, so: the newest comment
/// by `actor` written no later than the notification; for a mention it must mention the reader
/// (otherwise the mention was in the description and there is no comment to show).
pub fn comment_for(
    comments: &[CommentCandidate],
    actor: Uuid,
    notified_at: i64,
    mention: bool,
) -> Option<Uuid> {
    comments
        .iter()
        .filter(|c| c.author == actor && c.created_at <= notified_at + CLOCK_SKEW_MS)
        .filter(|c| !mention || c.mentions_me)
        .max_by_key(|c| c.created_at)
        .map(|c| c.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn tags_round_trip() {
        for issue in [Some(id(3)), None] {
            let t = NotificationTarget {
                workspace: id(1),
                notification: id(2),
                issue,
            };
            assert_eq!(NotificationTarget::from_tag(&t.to_tag()), Some(t));
        }
    }

    #[test]
    fn damaged_tags_are_rejected() {
        let a = id(1);
        for bad in [
            String::new(),
            "trk1".into(),
            format!("trk2:{a}:{a}:-"),
            format!("trk1:{a}:{a}"),
            format!("trk1:{a}:{a}:-:x"),
            format!("trk1:{a}:nope:-"),
            format!("trk1:{a}:{a}:nope"),
        ] {
            assert_eq!(NotificationTarget::from_tag(&bad), None, "{bad}");
        }
    }

    #[test]
    fn picks_the_actors_newest_comment_before_the_notification() {
        let c = |n, author, at, mentions_me| CommentCandidate {
            id: id(n),
            author: id(author),
            created_at: at,
            mentions_me,
        };
        let all = [
            c(1, 7, 1_000, true),
            c(2, 7, 2_000, false),
            c(3, 8, 2_500, true),
            c(4, 7, 900_000, true),
        ];
        assert_eq!(comment_for(&all, id(7), 2_100, false), Some(id(2)));
        assert_eq!(comment_for(&all, id(7), 2_100, true), Some(id(1)));
        assert_eq!(comment_for(&all, id(9), 2_100, false), None);
        assert_eq!(comment_for(&all[1..2], id(7), 2_100, true), None);
    }
}
