//! What the parts of an approval of `link_pr_to_issue` are compared by: equal rows, equal versions.
//!
//! Owns: `version`, `target`, `pull_version`, `issue_version`.
//! Not allowed: reading or writing anything.
use super::read::Found;
use model::*;
use sha2::{Digest, Sha256};
use tools::Target;

/// A row's fields as a version: equal rows, equal versions.
pub(super) fn version(fields: &Fields) -> String {
    let bytes = serde_json::to_vec(fields).unwrap_or_default();
    Sha256::digest(&bytes)
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(super) fn target(kind: &str, id: impl ToString, version: Option<String>) -> Target {
    Target {
        kind: kind.into(),
        id: id.to_string(),
        version,
    }
}

/// The parts of a pull request an approval is about: not when it was last touched, which a
/// comment changes.
pub(super) fn pull_version(found: &Found) -> String {
    let p = &found.pull;
    let text = format!("{}\n{}\n{}\n{}", p.title, p.branch, p.state, p.from_fork);
    Sha256::digest(text.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The parts of an issue an approval is about: which issue it is, as named to the person. Its
/// status, assignee or text moving on while the call waits changes nothing about the link.
pub(super) fn issue_version(issue: &Row) -> String {
    let named: Fields = ["team_id", "title"]
        .into_iter()
        .filter_map(|k| Some((k.to_string(), issue.fields.get(k)?.clone())))
        .collect();
    version(&named)
}
