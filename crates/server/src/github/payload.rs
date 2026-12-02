//! A delivery's JSON turned into the little the integration acts on.
//!
//! Owns: `Event`, `PullRequest`, `Push`, `Commit`, `Forge`, `parse`. GitLab's merge requests and
//! pushes are read into the same shapes (`super::gitlab`), so the same rules apply to both. A correct signature only says the
//! delivery came from the configured repository: titles, branch names and descriptions are written
//! by whoever opens a pull request, so every value is bounded and cleaned here, and web addresses
//! are built from the checked repository name, number and commit id, never copied.
//! Not allowed: IO, or deciding which issues are meant (`refs`).
use model::*;
use serde::Deserialize;

/// Most commits of one push that are read.
pub(super) const MAX_COMMITS: usize = 100;

#[derive(Debug, PartialEq)]
pub enum Event {
    Ping,
    Pull(PullRequest),
    Push(Push),
    /// Signed and well formed, but nothing to do.
    Ignored(&'static str),
}

/// Where a pull request or push comes from, and so how its addresses and links are written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Forge {
    GitHub,
    /// A GitLab instance, by its address (`https://gitlab.com`, from the server's settings).
    GitLab(String),
}

impl Forge {
    /// The connector's id.
    pub fn provider(&self) -> &'static str {
        match self {
            Forge::GitHub => "github",
            Forge::GitLab(_) => "gitlab",
        }
    }

    /// Read a stored delivery of kind `event`.
    pub fn parse(&self, event: &str, body: &[u8]) -> Result<Event, &'static str> {
        match self {
            Forge::GitHub => parse(event, body),
            Forge::GitLab(base) => super::gitlab::parse(base, event, body),
        }
    }

    /// Read one item of a stream as its connector lists it.
    pub fn listed(&self, repo: &str, item: &serde_json::Value) -> Result<Event, &'static str> {
        match self {
            Forge::GitHub => listed_pull(repo, item),
            Forge::GitLab(base) => super::gitlab::listed(base, repo, item),
        }
    }

    fn base(&self) -> &str {
        match self {
            Forge::GitHub => "https://github.com",
            Forge::GitLab(base) => base,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct PullRequest {
    pub forge: Forge,
    pub repo: String,
    pub number: i64,
    pub title: String,
    pub body: String,
    /// The branch the pull request comes from.
    pub branch: String,
    /// `GIT_OPEN`, `GIT_DRAFT`, `GIT_MERGED` or `GIT_CLOSED`.
    pub state: i64,
    /// It comes from another repository, so anybody may have written it.
    pub from_fork: bool,
    /// The title, description or target was edited.
    pub edited: bool,
    /// When GitHub last changed it (ms): older deliveries arrive late or are replays.
    pub updated_at: i64,
}

impl PullRequest {
    pub fn url(&self) -> String {
        match &self.forge {
            Forge::GitHub => format!("https://github.com/{}/pull/{}", self.repo, self.number),
            Forge::GitLab(base) => {
                format!("{base}/{}/-/merge_requests/{}", self.repo, self.number)
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Push {
    pub forge: Forge,
    pub repo: String,
    pub branch: String,
    pub to_default: bool,
    pub commits: Vec<Commit>,
}

impl Push {
    pub fn branch_url(&self) -> String {
        let between = match self.forge {
            Forge::GitHub => "",
            Forge::GitLab(_) => "/-",
        };
        format!(
            "{}/{}{between}/tree/{}",
            self.forge.base(),
            self.repo,
            encode_path(&self.branch)
        )
    }

    pub fn commit_url(&self, c: &Commit) -> String {
        match self.forge {
            Forge::GitHub => c.url(&self.repo),
            Forge::GitLab(_) => format!("{}/{}/-/commit/{}", self.forge.base(), self.repo, c.sha),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub message: String,
}

impl Commit {
    pub fn url(&self, repo: &str) -> String {
        format!("https://github.com/{repo}/commit/{}", self.sha)
    }
    /// The first line of the message.
    pub fn title(&self) -> String {
        clean_line(self.message.lines().next().unwrap_or_default())
    }
}

/// Percent-encode everything but unreserved characters and `/`.
pub(super) fn encode_path(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// One line of display text: no control or direction-override characters, bounded.
pub fn clean_line(s: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let plain: String = s
        .chars()
        .take(MAX_GIT_TITLE * 4)
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect();
    let joined = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(MAX_GIT_TITLE).collect()
}

/// `owner/name` as GitHub allows it.
fn repo_name(s: &str) -> Result<String, &'static str> {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
    };
    match s.split_once('/') {
        Some((owner, name)) if s.len() <= MAX_GIT_REPO && part(owner) && part(name) => {
            Ok(s.to_string())
        }
        _ => Err("not a repository name"),
    }
}

pub(super) fn branch_name(s: &str) -> Result<String, &'static str> {
    let ok = !s.is_empty()
        && s.chars().count() <= MAX_GIT_REFERENCE
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
        && !s.split('/').any(|p| p.is_empty() || p == "." || p == "..");
    ok.then(|| s.to_string()).ok_or("not a branch name")
}

pub(super) fn commit_sha(s: &str) -> Result<String, &'static str> {
    let ok = matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| s.to_ascii_lowercase()).ok_or("not a commit id")
}

/// `2026-01-31T12:34:56Z` (fractions and `+hh:mm` offsets accepted) as unix milliseconds.
pub(super) fn timestamp(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |from: usize, to: usize| -> Option<i64> {
        let part = s.get(from..to)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if separators.iter().any(|(at, c)| b.get(*at) != Some(c)) {
        return None;
    }
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, min, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 || sec > 60 {
        return None;
    }
    let mut rest = s.get(19..)?;
    if let Some(f) = rest.strip_prefix('.') {
        rest = f.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = match rest.as_bytes() {
        [b'Z'] => 0,
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let at = s.len() - 5;
            let minutes = num(at, at + 2)? * 60 + num(at + 3, at + 5)?;
            if *sign == b'+' { minutes } else { -minutes }
        }
        _ => return None,
    };
    // Days since 1970-01-01 (Howard Hinnant's civil-from-days, inverted).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((((days * 24 + h) * 60 + min - offset) * 60 + sec) * 1000)
}

#[derive(Deserialize)]
struct RawRepo {
    full_name: String,
    default_branch: Option<String>,
}

#[derive(Deserialize)]
struct RawHead {
    #[serde(rename = "ref")]
    branch: String,
    repo: Option<RawRepo>,
}

#[derive(Deserialize)]
struct RawPull {
    number: i64,
    title: String,
    body: Option<String>,
    state: String,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    merged: Option<bool>,
    merged_at: Option<String>,
    updated_at: String,
    head: RawHead,
}

#[derive(Deserialize)]
struct RawPullEvent {
    action: String,
    pull_request: RawPull,
    repository: RawRepo,
}

#[derive(Deserialize)]
struct RawCommit {
    id: String,
    message: String,
}

#[derive(Deserialize)]
struct RawPush {
    #[serde(rename = "ref")]
    full_ref: String,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    commits: Vec<RawCommit>,
    repository: RawRepo,
}

fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, &'static str> {
    serde_json::from_slice(body).map_err(|_| "the payload is not what this event sends")
}

fn pull(body: &[u8]) -> Result<Event, &'static str> {
    let raw: RawPullEvent = read(body)?;
    let p = raw.pull_request;
    if !(1..=1_000_000_000_000).contains(&p.number) {
        return Err("not a pull request number");
    }
    let repo = repo_name(&raw.repository.full_name)?;
    let state = if p.merged == Some(true) || p.merged_at.is_some() {
        GIT_MERGED
    } else if p.state == "closed" {
        GIT_CLOSED
    } else if p.draft == Some(true) {
        GIT_DRAFT
    } else {
        GIT_OPEN
    };
    let from_fork = p
        .head
        .repo
        .is_none_or(|r| !r.full_name.eq_ignore_ascii_case(&repo));
    Ok(Event::Pull(PullRequest {
        forge: Forge::GitHub,
        number: p.number,
        title: clean_line(&p.title),
        body: p.body.unwrap_or_default(),
        branch: branch_name(&p.head.branch)?,
        state,
        from_fork,
        edited: raw.action == "edited",
        updated_at: timestamp(&p.updated_at).ok_or("not a time")?,
        repo,
    }))
}

fn push(body: &[u8]) -> Result<Event, &'static str> {
    let raw: RawPush = read(body)?;
    let Some(branch) = raw.full_ref.strip_prefix("refs/heads/") else {
        return Ok(Event::Ignored("not a branch"));
    };
    if raw.deleted {
        return Ok(Event::Ignored("the branch was deleted"));
    }
    let commits = raw
        .commits
        .into_iter()
        .take(MAX_COMMITS)
        .map(|c| {
            Ok(Commit {
                sha: commit_sha(&c.id)?,
                message: c.message,
            })
        })
        .collect::<Result<_, &'static str>>()?;
    Ok(Event::Push(Push {
        forge: Forge::GitHub,
        repo: repo_name(&raw.repository.full_name)?,
        to_default: raw.repository.default_branch.as_deref() == Some(branch),
        branch: branch_name(branch)?,
        commits,
    }))
}

/// A pull request of `repo` as GitHub's API lists it, read like the one a delivery carries (and
/// never as an edit: what a title no longer names is only known from the delivery that edited it).
pub fn listed_pull(repo: &str, item: &serde_json::Value) -> Result<Event, &'static str> {
    let delivery = serde_json::json!({
        "action": "reconciled",
        "pull_request": item,
        "repository": { "full_name": repo },
    });
    pull(delivery.to_string().as_bytes())
}

/// Read the body of a delivery whose `X-GitHub-Event` is `event`.
pub fn parse(event: &str, body: &[u8]) -> Result<Event, &'static str> {
    match event {
        "ping" => read::<serde_json::Value>(body).map(|_| Event::Ping),
        "pull_request" => pull(body),
        "push" => push(body),
        _ => Ok(Event::Ignored("this event is not used")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as J, json};

    fn pr(change: impl Fn(&mut J)) -> Result<Event, &'static str> {
        let mut j = json!({
            "action": "opened",
            "repository": {"full_name": "Acme/app"},
            "pull_request": {
                "number": 12, "title": "Fix\u{202e} the\nlogin", "body": null, "state": "open",
                "draft": false, "merged": false, "merged_at": null,
                "updated_at": "2026-01-02T03:04:05Z",
                "html_url": "https://evil.test/phish",
                "head": {"ref": "ada/eng-1-x", "repo": {"full_name": "acme/App"}},
            },
        });
        change(&mut j);
        parse("pull_request", j.to_string().as_bytes())
    }

    fn unwrap_pr(e: Result<Event, &'static str>) -> PullRequest {
        match e {
            Ok(Event::Pull(p)) => p,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_pull_request_is_cleaned_and_its_address_built_here() {
        let p = unwrap_pr(pr(|_| {}));
        assert_eq!(p.title, "Fix the login");
        assert_eq!(p.url(), "https://github.com/Acme/app/pull/12");
        assert!(is_github_url(&p.url()));
        assert_eq!((p.state, p.from_fork, p.edited), (GIT_OPEN, false, false));
        assert_eq!(p.updated_at, 1_767_323_045_000);
    }

    #[test]
    fn states_and_forks_are_read_from_the_payload() {
        let state = |f: fn(&mut J)| unwrap_pr(pr(f)).state;
        assert_eq!(
            state(|j| j["pull_request"]["draft"] = json!(true)),
            GIT_DRAFT
        );
        assert_eq!(
            state(|j| j["pull_request"]["state"] = json!("closed")),
            GIT_CLOSED
        );
        assert_eq!(
            state(|j| j["pull_request"]["merged"] = json!(true)),
            GIT_MERGED
        );
        let fork = |f: fn(&mut J)| unwrap_pr(pr(f)).from_fork;
        assert!(fork(|j| j["pull_request"]["head"]["repo"] = J::Null));
        assert!(fork(
            |j| j["pull_request"]["head"]["repo"]["full_name"] = json!("mallory/app")
        ));
    }

    #[test]
    fn hostile_names_are_refused() {
        for bad in ["a", "a/b/c", "../b", "a/..", "a/b?x", "a@evil.test/b", ""] {
            assert!(
                pr(|j| j["repository"]["full_name"] = json!(bad)).is_err(),
                "{bad}"
            );
        }
        for bad in ["", "a b", "a/../b", "/a", "a\u{0}"] {
            assert!(
                pr(|j| j["pull_request"]["head"]["ref"] = json!(bad)).is_err(),
                "{bad:?}"
            );
        }
        assert!(pr(|j| j["pull_request"]["number"] = json!(-1)).is_err());
        assert!(pr(|j| j["pull_request"]["updated_at"] = json!("yesterday")).is_err());
        assert!(parse("pull_request", b"[]").is_err());
        assert!(parse("ping", b"not json").is_err());
    }

    #[test]
    fn pushes_to_branches_are_read_and_the_rest_ignored() {
        let push = |r: &str, deleted: bool, sha: &str| {
            let j = json!({
                "ref": r, "deleted": deleted,
                "repository": {"full_name": "a/b", "default_branch": "main"},
                "commits": [{"id": sha, "message": "fixes ENG-1\n\nbody"}],
            });
            parse("push", j.to_string().as_bytes())
        };
        let sha = "A".repeat(40);
        match push("refs/heads/ada/eng-1#2", false, &sha) {
            Ok(Event::Push(p)) => {
                assert!(!p.to_default);
                assert_eq!(p.branch_url(), "https://github.com/a/b/tree/ada/eng-1%232");
                assert!(is_github_url(&p.branch_url()));
                assert_eq!(p.commits[0].title(), "fixes ENG-1");
                assert!(is_github_url(&p.commits[0].url(&p.repo)));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            push("refs/heads/main", false, &sha),
            Ok(Event::Push(p)) if p.to_default
        ));
        assert!(matches!(
            push("refs/tags/v1", false, &sha),
            Ok(Event::Ignored(_))
        ));
        assert!(matches!(
            push("refs/heads/x", true, &sha),
            Ok(Event::Ignored(_))
        ));
        assert!(push("refs/heads/x", false, "../../x").is_err());
        assert_eq!(
            parse("issues", b"{}"),
            Ok(Event::Ignored("this event is not used"))
        );
    }

    #[test]
    fn times_with_offsets_and_fractions_agree() {
        let t = timestamp("2026-01-02T03:04:05Z").unwrap();
        assert_eq!(timestamp("2026-01-02T05:04:05+02:00"), Some(t));
        assert_eq!(timestamp("2026-01-02T01:34:05.250-01:30"), Some(t));
        assert_eq!(timestamp("1970-01-01T00:00:00Z"), Some(0));
        for bad in [
            "",
            "2026-13-01T00:00:00Z",
            "2026-01-02 03:04:05",
            "é026-01-02T03:04:05Z",
        ] {
            assert_eq!(timestamp(bad), None, "{bad}");
        }
    }
}
