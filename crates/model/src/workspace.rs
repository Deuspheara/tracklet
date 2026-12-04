//! The branch a person works on for an issue (`IssueWorkspace`, TRK-208): its id, the rules its
//! fields keep, and the chip shown for it, read from the issue's code links: "PR open" once a pull
//! or merge request of that branch is linked, else what the person said.
//!
//! Owns: `WORKSPACE_*`, `issue_workspace_id`, `is_branch_name`, `Chip`, `workspace_chip`, the
//! IssueWorkspace validation rules.
//! Not allowed: IO; keeping a local path (decided for TRK-208: never stored).
use crate::git::{GIT_BRANCH, GIT_CLOSED, GIT_DRAFT, GIT_MERGED, GIT_PULL_REQUEST, MAX_GIT_REPO};
use crate::meta::{ModelKind, NS};
use crate::row::Row;
use crate::value::{Fields, Value};
use uuid::Uuid;

// IssueWorkspace.status: how far the work has got, as its person says.
/// Changes not committed yet.
pub const WORKSPACE_UNCOMMITTED: i64 = 0;
/// Committed, not pushed.
pub const WORKSPACE_COMMITTED: i64 = 1;
pub const WORKSPACE_PUSHED: i64 = 2;

/// Longest branch name kept.
pub const MAX_BRANCH: usize = 256;

/// The one row of `user` working on `issue`: setting it twice (two calls, a retry) converges.
pub fn issue_workspace_id(issue: Uuid, user: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("issue_workspace:{issue}:{user}").as_bytes())
}

/// Whether `name` is a branch name git accepts (`git check-ref-format --branch`, simplified):
/// no spaces or control characters, none of `~^:?*[\`, no `..`, `@{` or `//`, not starting with
/// `-` or `/`, not ending with `/`, `.` or `.lock`, no part starting with `.`.
pub fn is_branch_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_BRANCH
        && name != "@"
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.ends_with(".lock")
        && !name.contains("..")
        && !name.contains("@{")
        && !name.contains("//")
        && !name.split('/').any(|part| part.starts_with('.'))
        && !name
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c))
}

/// The rule the `fields` of an `IssueWorkspace` break, if any (`None` for other models).
pub(crate) fn broken_rule(kind: ModelKind, fields: &Fields) -> Option<&'static str> {
    if kind != ModelKind::IssueWorkspace {
        return None;
    }
    let text = |f: &str| fields.get(f).and_then(Value::as_str);
    if text("branch").is_some_and(|b| !is_branch_name(b)) {
        return Some("not a branch name git accepts");
    }
    if text("repo")
        .is_some_and(|r| r.chars().count() > MAX_GIT_REPO || r.contains(char::is_whitespace))
    {
        return Some("not a repository name");
    }
    if fields
        .get("status")
        .and_then(Value::as_int)
        .is_some_and(|s| !(WORKSPACE_UNCOMMITTED..=WORKSPACE_PUSHED).contains(&s))
    {
        return Some("unknown branch status");
    }
    None
}

/// What the chip of a branch says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Uncommitted,
    Committed,
    Pushed,
    /// A pull request (GitHub) or merge request (GitLab) of the branch, open.
    Open {
        merge_request: bool,
    },
    Draft {
        merge_request: bool,
    },
    Merged,
    Closed,
}

impl Chip {
    /// The word the API answers: `uncommitted`, `committed`, `pushed`, `pr_open`, `mr_open`,
    /// `pr_draft`, `mr_draft`, `merged`, `closed`.
    pub fn code(self) -> &'static str {
        match self {
            Chip::Uncommitted => "uncommitted",
            Chip::Committed => "committed",
            Chip::Pushed => "pushed",
            Chip::Open {
                merge_request: false,
            } => "pr_open",
            Chip::Open {
                merge_request: true,
            } => "mr_open",
            Chip::Draft {
                merge_request: false,
            } => "pr_draft",
            Chip::Draft {
                merge_request: true,
            } => "mr_draft",
            Chip::Merged => "merged",
            Chip::Closed => "closed",
        }
    }

    /// As the screens write it.
    pub fn label(self) -> &'static str {
        match self {
            Chip::Uncommitted => "Uncommitted",
            Chip::Committed => "Committed",
            Chip::Pushed => "Pushed",
            Chip::Open {
                merge_request: false,
            } => "PR open",
            Chip::Open {
                merge_request: true,
            } => "MR open",
            Chip::Draft {
                merge_request: false,
            } => "Draft PR",
            Chip::Draft {
                merge_request: true,
            } => "Draft MR",
            Chip::Merged => "Merged",
            Chip::Closed => "Closed",
        }
    }
}

/// Whether a link row (`GitLink` or `ExternalLink`) is of `branch` in `repo` (any repository
/// when `repo` is empty). Branch names compare exactly, repositories without case.
fn of_branch(link: &Row, kind: i64, branch: &str, repo: &str) -> bool {
    matches!(link.model, ModelKind::GitLink | ModelKind::ExternalLink)
        && link.int("kind") == kind
        && link.str("reference") == branch
        && (repo.is_empty() || link.str("repo").eq_ignore_ascii_case(repo))
}

/// The chip of the branch `workspace` (an `IssueWorkspace` row), read from `links`, the code
/// links of its issue: its newest pull or merge request says it; else a branch link of the same
/// name (GitHub saw the push) is "Pushed"; else what the person said. The link that decided, if
/// any, comes with it.
pub fn workspace_chip<'a>(workspace: &Row, links: &[&'a Row]) -> (Chip, Option<&'a Row>) {
    let branch = workspace.str("branch");
    let repo = workspace.str("repo");
    let pull = links
        .iter()
        .filter(|l| of_branch(l, GIT_PULL_REQUEST, branch, repo))
        .max_by_key(|l| (l.int("source_updated_at"), l.id));
    if let Some(link) = pull {
        let merge_request =
            link.model == ModelKind::ExternalLink && link.str("provider") == "gitlab";
        let chip = match link.int("state") {
            GIT_MERGED => Chip::Merged,
            GIT_CLOSED => Chip::Closed,
            GIT_DRAFT => Chip::Draft { merge_request },
            _ => Chip::Open { merge_request },
        };
        return (chip, Some(link));
    }
    if let Some(link) = links
        .iter()
        .find(|l| of_branch(l, GIT_BRANCH, branch, repo))
    {
        return (Chip::Pushed, Some(link));
    }
    let said = match workspace.int("status") {
        WORKSPACE_PUSHED => Chip::Pushed,
        WORKSPACE_COMMITTED => Chip::Committed,
        _ => Chip::Uncommitted,
    };
    (said, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_names_follow_git() {
        for good in [
            "main",
            "be-trk-208",
            "feature/feedback-api",
            "fix/a.b",
            "a_b-c/1",
        ] {
            assert!(is_branch_name(good), "{good}");
        }
        let long = "a".repeat(MAX_BRANCH + 1);
        for bad in [
            "",
            "@",
            "-x",
            "/x",
            "x/",
            "x.",
            "x.lock",
            "a..b",
            "a@{1",
            "a//b",
            "a/.b",
            ".a",
            "a b",
            "a\tb",
            "a~1",
            "a^",
            "a:b",
            "a?",
            "a*",
            "a[b",
            "a\\b",
            long.as_str(),
        ] {
            assert!(!is_branch_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn one_row_per_issue_and_person() {
        let (i, u) = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert_eq!(issue_workspace_id(i, u), issue_workspace_id(i, u));
        assert_ne!(issue_workspace_id(i, u), issue_workspace_id(u, i));
    }
}
