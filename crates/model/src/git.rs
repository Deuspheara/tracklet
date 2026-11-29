//! The GitHub link rows shown on issues: their kinds and states, their deterministic ids, the only
//! URLs they may carry and the rules their fields keep.
//!
//! Owns: `GIT_*`, `github_actor_id`, `git_source_id`, `git_link_id`, `is_github_url`, the GitLink
//! validation rules.
//! Not allowed: IO, reading webhook payloads (the server does that).
use crate::meta::{ModelKind, NS};
use crate::value::{Fields, Value};
use uuid::Uuid;

// GitLink.kind
pub const GIT_PULL_REQUEST: i64 = 0;
pub const GIT_BRANCH: i64 = 1;
pub const GIT_COMMIT: i64 = 2;
// GitLink.state. A branch or a commit is `OPEN` until it reaches the default branch (`MERGED`).
pub const GIT_OPEN: i64 = 0;
pub const GIT_DRAFT: i64 = 1;
pub const GIT_MERGED: i64 = 2;
pub const GIT_CLOSED: i64 = 3;

/// `IssueHistory.field` of an entry written for a GitHub link: `from_value` is the event
/// (`linked`, `opened`, `draft`, `merged`, `closed`) and `to_value` the link's label.
pub const GIT_HISTORY_FIELD: &str = "github";
/// The name activity written by the integration is shown under.
pub const GITHUB_ACTOR_NAME: &str = "GitHub";

pub const MAX_GIT_TITLE: usize = 300;
pub const MAX_GIT_REPO: usize = 200;
pub const MAX_GIT_REFERENCE: usize = 256;
pub const MAX_GIT_URL: usize = 1024;

/// The actor of everything the GitHub integration does in workspace `ws`. It is no member and has
/// no account: nobody can sign in as it.
pub fn github_actor_id(ws: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("github:{ws}").as_bytes())
}

/// Identifies one thing on GitHub (a pull request by number, a branch by name, a commit by sha)
/// across all the issues it is linked to. Repository names ignore case.
pub fn git_source_id(ws: Uuid, repo: &str, kind: i64, key: &str) -> Uuid {
    let repo = repo.to_ascii_lowercase();
    Uuid::new_v5(&NS, format!("git:{ws}:{repo}:{kind}:{key}").as_bytes())
}

/// The one link row between `issue` and a source, so redelivered events converge.
pub fn git_link_id(issue: Uuid, source: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("git_link:{issue}:{source}").as_bytes())
}

/// Whether `url` is an `https://github.com/...` page address that is safe to show and open: the
/// host cannot be anything else (no user info, port or look-alike domain), and nothing in it needs
/// quoting.
pub fn is_github_url(url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://github.com/") else {
        return false;
    };
    url.len() <= MAX_GIT_URL
        && !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~/%+".contains(&b))
        && !path.split('/').any(|s| s == "." || s == "..")
}

/// The rule the `fields` of a GitHub link break, if any (`None` for other models).
pub(crate) fn broken_rule(kind: ModelKind, fields: &Fields, insert: bool) -> Option<&'static str> {
    if kind != ModelKind::GitLink {
        return None;
    }
    let text = |f: &str| fields.get(f).and_then(Value::as_str);
    let longer = |f: &str, max: usize| text(f).is_some_and(|t| t.chars().count() > max);
    let outside = |f: &str, max: i64| {
        fields
            .get(f)
            .and_then(Value::as_int)
            .is_some_and(|v| !(0..=max).contains(&v))
    };
    if outside("kind", GIT_COMMIT) {
        return Some("unknown link kind");
    }
    if outside("state", GIT_CLOSED) {
        return Some("unknown link state");
    }
    if text("url").is_some_and(|u| !is_github_url(u)) {
        return Some("a link must point to https://github.com");
    }
    if longer("title", MAX_GIT_TITLE)
        || longer("repo", MAX_GIT_REPO)
        || longer("reference", MAX_GIT_REFERENCE)
    {
        return Some("link text too long");
    }
    if insert {
        let id = |f: &str| fields.get(f).and_then(Value::as_id);
        let canonical = id("issue_id")
            .zip(id("source_id"))
            .map(|(i, s)| git_link_id(i, s));
        if canonical.is_none() || id("id") != canonical {
            return Some("link id must derive from its issue and source");
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::ClientSchema;
    use crate::entities::{ALL_METAS, GitLink};
    use crate::meta::Entity;
    use crate::row::{Row, groups_for};
    use crate::validate::validate_fields;

    fn link() -> GitLink {
        let issue = Uuid::from_u128(2);
        let source = git_source_id(Uuid::from_u128(9), "Acme/App", GIT_PULL_REQUEST, "12");
        GitLink {
            id: git_link_id(issue, source),
            team_id: Uuid::from_u128(8),
            issue_id: issue,
            source_id: source,
            kind: GIT_PULL_REQUEST,
            repo: "Acme/App".into(),
            number: 12,
            reference: "ada/eng-12-fix".into(),
            title: "Fix login".into(),
            url: "https://github.com/Acme/App/pull/12".into(),
            state: GIT_OPEN,
            closing: true,
            created_at: 1,
            source_updated_at: 1,
        }
    }

    #[test]
    fn link_rows_validate_and_follow_their_team() {
        let l = link();
        let row = Row::from_entity(&l);
        assert_eq!(row.to_entity::<GitLink>(), Some(l.clone()));
        validate_fields(ModelKind::GitLink, &row.fields, true).unwrap();
        assert_eq!(
            groups_for(ModelKind::GitLink, Uuid::from_u128(9), l.id, &row.fields),
            vec![l.team_id]
        );
        let bad = |change: fn(&mut GitLink)| {
            let mut l = link();
            change(&mut l);
            validate_fields(ModelKind::GitLink, &l.to_fields(), true).is_err()
        };
        assert!(bad(|l| l.url = "https://github.com.evil.test/a/b".into()));
        assert!(bad(|l| l.kind = 7));
        assert!(bad(|l| l.state = -1));
        assert!(bad(|l| l.title = "x".repeat(MAX_GIT_TITLE + 1)));
        assert!(bad(|l| l.id = Uuid::from_u128(1)));
    }

    #[test]
    fn only_plain_github_https_addresses_pass() {
        for ok in [
            "https://github.com/a/b/pull/1",
            "https://github.com/a-b/c.d/tree/ada/eng-1-x%23y",
            "https://github.com/a/b/commit/0f3c",
        ] {
            assert!(is_github_url(ok), "{ok}");
        }
        for no in [
            "http://github.com/a/b",
            "https://github.com",
            "https://github.com/",
            "https://github.com:443/a",
            "https://github.com@evil.test/a",
            "https://user@github.com/a",
            "https://github.com.evil.test/a",
            "https://gist.github.com/a",
            "https://github.com/a/../../b",
            "https://github.com/a b",
            "https://github.com/a?next=x",
            "https://github.com/a#frag",
            "https://github.com/a\\@evil.test",
            "https://github.com/\u{202e}a",
            "javascript:alert(1)",
        ] {
            assert!(!is_github_url(no), "{no}");
        }
    }

    #[test]
    fn a_source_is_one_per_workspace_whatever_the_case_of_the_repository() {
        let ws = Uuid::from_u128(1);
        assert_eq!(
            git_source_id(ws, "A/B", GIT_PULL_REQUEST, "1"),
            git_source_id(ws, "a/b", GIT_PULL_REQUEST, "1")
        );
        assert_ne!(
            git_source_id(ws, "a/b", GIT_PULL_REQUEST, "1"),
            git_source_id(Uuid::from_u128(2), "a/b", GIT_PULL_REQUEST, "1")
        );
    }

    #[test]
    fn a_release_without_links_is_served_and_sent_none() {
        let before = ALL_METAS
            .iter()
            .position(|m| m.kind == ModelKind::GitLink)
            .expect("registered");
        let hash = crate::meta::compute_schema_hash(&ALL_METAS[..before]);
        let old = ClientSchema::of_hash(hash).expect("still recognised");
        assert!(!old.knows(ModelKind::GitLink) && old.knows(ModelKind::IssueTemplate));
        let mut history = Fields::new();
        history.insert("field".into(), Value::Str(GIT_HISTORY_FIELD.into()));
        assert!(!old.understands(ModelKind::IssueHistory, &history));
        assert!(ClientSchema::CURRENT.understands(ModelKind::IssueHistory, &history));
        assert!(old.understands(ModelKind::IssueHistory, &Fields::new()));
    }
}
