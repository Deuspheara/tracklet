//! The code links shown on issues: GitHub's (`GitLink`) and other products' (`ExternalLink`, ADR
//! 0031), their kinds and states, their deterministic ids, the only URLs they may carry and the
//! rules their fields keep, and the actors connectors write as.
//!
//! Owns: `GIT_*`, `EXTERNAL_*`, `github_actor_id`, `connector_actor_id`, `connector_actor_name`,
//! `git_source_id`, `git_link_id`, `external_source_id`, `external_link_id`, `is_github_url`,
//! `is_external_url`, the GitLink and ExternalLink validation rules.
//! Not allowed: IO, reading webhook payloads (the server does that).
use crate::meta::{ModelKind, NS};
use crate::value::{Fields, Value};
use uuid::Uuid;

// GitLink.kind
pub const GIT_PULL_REQUEST: i64 = 0;
pub const GIT_BRANCH: i64 = 1;
pub const GIT_COMMIT: i64 = 2;
/// `ExternalLink.kind` only: an issue at another product (a Sentry issue, ADR 0032). Its `state` is
/// `GIT_OPEN` (unresolved) or `GIT_CLOSED` (resolved).
pub const EXTERNAL_ISSUE: i64 = 3;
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

/// `IssueHistory.field` of an entry written for an `ExternalLink`: like `GIT_HISTORY_FIELD`, and
/// sent only to builds that know `ExternalLink`.
pub const EXTERNAL_HISTORY_FIELD: &str = "external";
/// The connectors that write issue activity, with the names it is shown under.
pub const CONNECTOR_ACTORS: [(&str, &str); 3] = [
    ("github", GITHUB_ACTOR_NAME),
    ("gitlab", "GitLab"),
    ("sentry", "Sentry"),
];
pub const MAX_EXTERNAL_PROVIDER: usize = 40;

/// The actor of everything the GitHub integration does in workspace `ws`. It is no member and has
/// no account: nobody can sign in as it.
pub fn github_actor_id(ws: Uuid) -> Uuid {
    connector_actor_id(ws, "github")
}

/// The actor of what connector `provider` does in workspace `ws`; `github_actor_id` for GitHub.
pub fn connector_actor_id(ws: Uuid, provider: &str) -> Uuid {
    Uuid::new_v5(&NS, format!("{provider}:{ws}").as_bytes())
}

/// The name `actor` is shown under when it is a connector's actor in workspace `ws`.
pub fn connector_actor_name(ws: Uuid, actor: Uuid) -> Option<&'static str> {
    CONNECTOR_ACTORS
        .iter()
        .find(|(provider, _)| connector_actor_id(ws, provider) == actor)
        .map(|(_, name)| *name)
}

/// Whether `actor` is one of the connectors' actors in workspace `ws`.
pub fn is_connector_actor(ws: Uuid, actor: Uuid) -> bool {
    connector_actor_name(ws, actor).is_some()
}

/// Identifies one thing at another product (a merge request by number, a branch by name, a
/// commit by sha) across all the issues it names. Never equal to a GitHub source.
pub fn external_source_id(ws: Uuid, provider: &str, repo: &str, kind: i64, key: &str) -> Uuid {
    let repo = repo.to_ascii_lowercase();
    Uuid::new_v5(
        &NS,
        format!("external:{provider}:{ws}:{repo}:{kind}:{key}").as_bytes(),
    )
}

/// The one `ExternalLink` row between `issue` and a source.
pub fn external_link_id(issue: Uuid, source: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("external_link:{issue}:{source}").as_bytes())
}

/// Whether `url` is an `https://` page address that is safe to show and open: a plain host (with a
/// port at most), no user name or password, and nothing that needs quoting. The host itself is the
/// server's to choose (a self-managed GitLab has its own).
pub fn is_external_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (name, port) = host.split_once(':').unwrap_or((host, ""));
    let name_ok = !name.is_empty()
        && name.contains('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && !name.starts_with(['.', '-'])
        && !name.ends_with(['.', '-']);
    let port_ok = port.is_empty() || (port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit()));
    url.len() <= MAX_GIT_URL
        && name_ok
        && port_ok
        && !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~/%+!".contains(&b))
        && !path.split('/').any(|s| s == "." || s == "..")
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

/// The rule the `fields` of a code link break, if any (`None` for other models).
pub(crate) fn broken_rule(kind: ModelKind, fields: &Fields, insert: bool) -> Option<&'static str> {
    let external = match kind {
        ModelKind::GitLink => false,
        ModelKind::ExternalLink => true,
        _ => return None,
    };
    let text = |f: &str| fields.get(f).and_then(Value::as_str);
    let longer = |f: &str, max: usize| text(f).is_some_and(|t| t.chars().count() > max);
    let outside = |f: &str, max: i64| {
        fields
            .get(f)
            .and_then(Value::as_int)
            .is_some_and(|v| !(0..=max).contains(&v))
    };
    if outside("kind", if external { EXTERNAL_ISSUE } else { GIT_COMMIT }) {
        return Some("unknown link kind");
    }
    if outside("state", GIT_CLOSED) {
        return Some("unknown link state");
    }
    if !external && text("url").is_some_and(|u| !is_github_url(u)) {
        return Some("a link must point to https://github.com");
    }
    if external && text("url").is_some_and(|u| !is_external_url(u)) {
        return Some("a link must be a plain https address");
    }
    let provider_ok = |p: &str| {
        !p.is_empty()
            && p.len() <= MAX_EXTERNAL_PROVIDER
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    if external && text("provider").is_some_and(|p| !provider_ok(p)) {
        return Some("unknown link provider");
    }
    if longer("title", MAX_GIT_TITLE)
        || longer("repo", MAX_GIT_REPO)
        || longer("reference", MAX_GIT_REFERENCE)
    {
        return Some("link text too long");
    }
    if insert {
        let id = |f: &str| fields.get(f).and_then(Value::as_id);
        let derive = if external {
            external_link_id
        } else {
            git_link_id
        };
        let canonical = id("issue_id")
            .zip(id("source_id"))
            .map(|(i, s)| derive(i, s));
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
    fn external_links_validate_with_their_own_ids_and_addresses() {
        use crate::entities::ExternalLink;
        let ws = Uuid::from_u128(9);
        let issue = Uuid::from_u128(2);
        let source = external_source_id(ws, "gitlab", "Group/App", GIT_PULL_REQUEST, "12");
        assert_ne!(
            source,
            git_source_id(ws, "Group/App", GIT_PULL_REQUEST, "12")
        );
        let l = ExternalLink {
            id: external_link_id(issue, source),
            team_id: Uuid::from_u128(8),
            issue_id: issue,
            source_id: source,
            provider: "gitlab".into(),
            kind: GIT_PULL_REQUEST,
            repo: "group/app".into(),
            number: 12,
            reference: "eng-12-fix".into(),
            title: "Fix login".into(),
            url: "https://gitlab.com/group/app/-/merge_requests/12".into(),
            state: GIT_OPEN,
            closing: true,
            created_at: 1,
            source_updated_at: 1,
        };
        validate_fields(ModelKind::ExternalLink, &l.to_fields(), true).unwrap();
        let bad = |change: fn(&mut ExternalLink)| {
            let mut l = l.clone();
            change(&mut l);
            validate_fields(ModelKind::ExternalLink, &l.to_fields(), true).is_err()
        };
        assert!(bad(|l| l.url = "http://gitlab.com/a".into()));
        assert!(bad(|l| l.provider = "Git Lab".into()));
        assert!(bad(|l| l.id = git_link_id(l.issue_id, l.source_id)));
        assert!(bad(|l| l.state = 9));
        assert!(bad(|l| l.kind = EXTERNAL_ISSUE + 1));
        let mut sentry = l.clone();
        sentry.kind = EXTERNAL_ISSUE;
        validate_fields(ModelKind::ExternalLink, &sentry.to_fields(), true).unwrap();
        assert_eq!(connector_actor_id(ws, "github"), github_actor_id(ws));
        assert_eq!(
            connector_actor_name(ws, connector_actor_id(ws, "gitlab")),
            Some("GitLab")
        );
        assert!(!is_connector_actor(ws, Uuid::from_u128(1)));
    }

    #[test]
    fn only_plain_https_addresses_pass_for_external_links() {
        for ok in [
            "https://gitlab.com/a/b/-/merge_requests/1",
            "https://git.example.org:8443/a/b/-/tree/eng-1",
        ] {
            assert!(is_external_url(ok), "{ok}");
        }
        for no in [
            "http://gitlab.com/a",
            "https://gitlab.com",
            "https://gitlab.com/",
            "https://user@gitlab.com/a",
            "https://gitlab.com:x/a",
            "https://localhost/a",
            "https://gitlab.com/a/../b",
            "https://gitlab.com/a b",
            "https://gitlab.com/a?x=1",
            "https://gitlab.com/a#f",
            "javascript:alert(1)",
        ] {
            assert!(!is_external_url(no), "{no}");
        }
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
