//! State of links and notification clicks coming from outside: what is waiting to be opened, the
//! comment to reveal (and the scroll to it) and the invitation awaiting the user's confirmation.
//!
//! Owns: plain data types (no rendering) and the pure waiting rule `next_step`; mutations live in
//! `app/actions/open.rs` and `app/actions/links.rs`.
use crate::data::View;
use crate::services::deep_link::DeepLink;
use crate::services::notify::NotificationTarget;
use gpui::FocusHandle;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use uuid::Uuid;
use web_time::Instant;

/// Once the data is current, how long a missing target may still show up.
pub const MISSING_GRACE: Duration = Duration::from_secs(3);
/// How long to wait for the connection before giving up on a target that is not local.
pub const OFFLINE_LIMIT: Duration = Duration::from_secs(60);
/// How long to wait for the comments of an opened issue.
pub const REVEAL_LIMIT: Duration = Duration::from_secs(10);

/// Where a resolved link or notification leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    Page(View),
    Issue(Uuid),
    /// The composer, filled in from a link.
    Compose(Box<crate::services::new_issue_link::NewIssueLink>),
}

/// Something to navigate to once the data holds it.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenTarget {
    Link(DeepLink),
    Notification(NotificationTarget),
}

/// The navigation waiting to happen (the newest request wins).
#[derive(Clone, Debug)]
pub struct PendingOpen {
    pub target: OpenTarget,
    /// The comment the link points into.
    pub comment: Option<Uuid>,
    pub since: Instant,
}

/// What names the comment to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealSource {
    /// The comment a notification is about.
    Notification(Uuid),
    /// A comment link.
    Comment(Uuid),
}

/// A comment to show once the issue's comments are loaded.
#[derive(Clone, Copy, Debug)]
pub struct RevealComment {
    pub issue: Uuid,
    pub source: RevealSource,
    pub since: Instant,
    /// The comment already brought into view (a better match may still be loading).
    pub shown: Option<Uuid>,
}

/// Frames a reveal scroll may take to settle before it gives the feed back to the user.
const SCROLL_STEPS: u8 = 6;

/// The scroll to one comment, carried out by its card while it is painted
/// (`screens/shared/comment_anchor.rs`). Clones share the progress.
#[derive(Clone, Debug)]
pub struct CommentScroll {
    pub comment: Uuid,
    left: Rc<Cell<u8>>,
}

impl CommentScroll {
    pub fn new(comment: Uuid) -> Self {
        CommentScroll {
            comment,
            left: Rc::new(Cell::new(SCROLL_STEPS)),
        }
    }
    /// The feed still has to move.
    pub fn pending(&self) -> bool {
        self.left.get() > 0
    }
    /// One adjustment was made.
    pub fn step(&self) {
        self.left.set(self.left.get().saturating_sub(1));
    }
    /// The comment is in place.
    pub fn finish(&self) {
        self.left.set(0);
    }
}

/// An invitation link waiting for the user to accept or dismiss it.
#[derive(Clone)]
pub struct InvitePrompt {
    pub code: String,
    /// Focus of the Cancel button, the default.
    pub cancel: FocusHandle,
    /// Move focus to Cancel on the next render (opening has no window at hand in every caller).
    pub focus_pending: bool,
}

#[derive(Default)]
pub struct LinkState {
    pub pending: Option<PendingOpen>,
    pub reveal: Option<RevealComment>,
    pub scroll: Option<CommentScroll>,
    pub invite: Option<InvitePrompt>,
}

/// What to do with a pending target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Open,
    Wait,
    GiveUp,
}

/// `found`: the target exists locally. `current`: the client has caught up with the server.
pub fn next_step(found: bool, current: bool, waited: Duration) -> Step {
    if found {
        Step::Open
    } else if (current && waited >= MISSING_GRACE) || waited >= OFFLINE_LIMIT {
        Step::GiveUp
    } else {
        Step::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_data_before_giving_up() {
        let short = Duration::from_secs(1);
        assert_eq!(next_step(true, false, short), Step::Open);
        assert_eq!(next_step(false, true, short), Step::Wait);
        assert_eq!(next_step(false, true, MISSING_GRACE), Step::GiveUp);
        assert_eq!(next_step(false, false, MISSING_GRACE), Step::Wait);
        assert_eq!(next_step(false, false, OFFLINE_LIMIT), Step::GiveUp);
    }
}
