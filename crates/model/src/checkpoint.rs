//! Where a person, an agent mostly, stands on an issue and what shows it (`IssueCheckpoint`,
//! TRK-445): its id and the rules its fields keep, so another session can take the work up.
//!
//! Owns: `MAX_CHECKPOINT_*`, `issue_checkpoint_id`, the IssueCheckpoint validation rules.
//! Not allowed: IO; markup or loading what a link points at (a link is only ever shown).
use crate::meta::{ModelKind, NS};
use crate::value::{Fields, Value};
use uuid::Uuid;

/// Longest `step`, in characters.
pub const MAX_CHECKPOINT_STEP: usize = 500;
/// Longest `next`, `tests`, `not_verified` and link, in characters.
pub const MAX_CHECKPOINT_TEXT: usize = 2_000;

/// The one row of `user` on `issue`: writing it twice converges.
pub fn issue_checkpoint_id(issue: Uuid, user: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("issue_checkpoint:{issue}:{user}").as_bytes())
}

/// Whether `link` is empty (none) or one `https` address.
fn is_link(link: &str) -> bool {
    link.is_empty()
        || link.strip_prefix("https://").is_some_and(|rest| {
            !rest.starts_with('/')
                && !rest.is_empty()
                && !link.chars().any(|c| c.is_whitespace() || c.is_control())
        })
}

/// The rule the `fields` of an `IssueCheckpoint` break, if any (`None` for other models).
pub(crate) fn broken_rule(kind: ModelKind, fields: &Fields) -> Option<&'static str> {
    if kind != ModelKind::IssueCheckpoint {
        return None;
    }
    let text = |f: &str| fields.get(f).and_then(Value::as_str);
    let longer = |f: &str, max: usize| text(f).is_some_and(|t| t.chars().count() > max);
    if text("step").is_some_and(|t| t.trim().is_empty()) || longer("step", MAX_CHECKPOINT_STEP) {
        return Some("a step must be 1..=500 characters");
    }
    if ["next", "tests", "not_verified", "pr_url", "capture_url"]
        .iter()
        .any(|f| longer(f, MAX_CHECKPOINT_TEXT))
    {
        return Some("checkpoint text too long");
    }
    if ["pr_url", "capture_url"]
        .iter()
        .any(|f| text(f).is_some_and(|l| !is_link(l)))
    {
        return Some("a proof link must be an https address");
    }
    None
}
