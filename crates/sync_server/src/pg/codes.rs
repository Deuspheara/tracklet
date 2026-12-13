//! How an action is written in `sync_actions.action`.
//!
//! Owns: `action_code`, `action_from`. Not allowed: queries.
use protocol::Action;

pub(super) fn action_code(a: Action) -> i16 {
    match a {
        Action::Insert => 0,
        Action::Update => 1,
        Action::Delete => 2,
        Action::Archive => 3,
        Action::Unarchive => 4,
        Action::Covering => 5,
    }
}
pub(super) fn action_from(c: i16) -> Action {
    match c {
        0 => Action::Insert,
        1 => Action::Update,
        2 => Action::Delete,
        3 => Action::Archive,
        4 => Action::Unarchive,
        _ => Action::Covering,
    }
}
