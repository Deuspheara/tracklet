//! GitLab's deliveries and listed merge requests read into the shapes GitHub's are (`payload`), so
//! that the same plan links and moves issues for both (ADR 0031). As for GitHub, everything in a
//! body is written by whoever opened the merge request: bounded and cleaned here, and addresses
//! are built from the instance's address, the checked project path, number and commit id.
//!
//! Owns: `parse`, `listed`.
//! Not allowed: IO, or deciding which issues are meant.
use super::payload::*;
use model::*;
use serde::Deserialize;
use serde_json::Value;

/// A project path as GitLab allows it (`group/sub/project`).
fn project_path(s: &str) -> Result<String, &'static str> {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
    };
    let parts: Vec<&str> = s.split('/').collect();
    let ok = parts.len() >= 2 && s.len() <= MAX_GIT_REPO && parts.iter().all(|p| part(p));
    ok.then(|| s.to_string()).ok_or("not a project path")
}

/// GitLab writes times as `2026-01-31T12:34:56.789Z`, or in hooks `2026-01-31 12:34:56 UTC`.
fn time(s: &str) -> Option<i64> {
    if let Some(plain) = s.strip_suffix(" UTC")
        && plain.len() == 19
    {
        return timestamp(&format!("{}T{}Z", &plain[..10], &plain[11..]));
    }
    timestamp(s)
}

#[derive(Deserialize)]
struct RawProject {
    path_with_namespace: String,
    default_branch: Option<String>,
}

#[derive(Deserialize)]
struct RawMr {
    iid: i64,
    title: String,
    description: Option<String>,
    state: String,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    work_in_progress: Option<bool>,
    source_branch: String,
    source_project_id: Option<i64>,
    target_project_id: Option<i64>,
    updated_at: String,
    #[serde(default)]
    action: Option<String>,
}

#[derive(Deserialize)]
struct RawMrEvent {
    project: RawProject,
    object_attributes: RawMr,
    #[serde(default)]
    changes: Value,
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
    after: String,
    #[serde(default)]
    commits: Vec<RawCommit>,
    project: RawProject,
}

fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, &'static str> {
    serde_json::from_slice(body).map_err(|_| "the payload is not what this event sends")
}

fn merge_request(base: &str, repo: String, m: RawMr, edited: bool) -> Result<Event, &'static str> {
    if !(1..=1_000_000_000_000).contains(&m.iid) {
        return Err("not a merge request number");
    }
    let state = match m.state.as_str() {
        "merged" => GIT_MERGED,
        "closed" | "locked" => GIT_CLOSED,
        _ if m.draft == Some(true) || m.work_in_progress == Some(true) => GIT_DRAFT,
        _ => GIT_OPEN,
    };
    let from_fork = match (m.source_project_id, m.target_project_id) {
        (Some(source), Some(target)) => source != target,
        _ => true,
    };
    Ok(Event::Pull(PullRequest {
        forge: Forge::GitLab(base.to_string()),
        repo,
        number: m.iid,
        title: clean_line(&m.title),
        body: m.description.unwrap_or_default(),
        branch: branch_name(&m.source_branch)?,
        state,
        from_fork,
        edited,
        updated_at: time(&m.updated_at).ok_or("not a time")?,
    }))
}

fn merge_request_event(base: &str, body: &[u8]) -> Result<Event, &'static str> {
    let raw: RawMrEvent = read(body)?;
    let repo = project_path(&raw.project.path_with_namespace)?;
    let changed = |k: &str| raw.changes.get(k).is_some();
    let edited = raw.object_attributes.action.as_deref() == Some("update")
        && (changed("title") || changed("description") || changed("target_branch"));
    merge_request(base, repo, raw.object_attributes, edited)
}

fn push(base: &str, body: &[u8]) -> Result<Event, &'static str> {
    let raw: RawPush = read(body)?;
    let Some(branch) = raw.full_ref.strip_prefix("refs/heads/") else {
        return Ok(Event::Ignored("not a branch"));
    };
    if !raw.after.is_empty() && raw.after.bytes().all(|b| b == b'0') {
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
        forge: Forge::GitLab(base.to_string()),
        repo: project_path(&raw.project.path_with_namespace)?,
        to_default: raw.project.default_branch.as_deref() == Some(branch),
        branch: branch_name(branch)?,
        commits,
    }))
}

/// Read a stored delivery of kind `event` (`merge_request`, `push`) from GitLab at `base`.
pub fn parse(base: &str, event: &str, body: &[u8]) -> Result<Event, &'static str> {
    match event {
        "merge_request" => merge_request_event(base, body),
        "push" => push(base, body),
        _ => Ok(Event::Ignored("this event is not used")),
    }
}

/// A merge request of project `repo` as GitLab's API lists it (never as an edit).
pub fn listed(base: &str, repo: &str, item: &Value) -> Result<Event, &'static str> {
    let raw: RawMr =
        serde_json::from_value(item.clone()).map_err(|_| "not a merge request as listed")?;
    merge_request(base, project_path(repo)?, raw, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BASE: &str = "https://gitlab.com";

    fn mr(change: impl Fn(&mut Value)) -> Result<Event, &'static str> {
        let mut j = json!({
            "object_kind": "merge_request",
            "project": { "path_with_namespace": "acme/sub/app", "default_branch": "main" },
            "object_attributes": {
                "iid": 7, "title": "ENG-1\u{202e} fix", "description": null, "state": "opened",
                "draft": false, "source_branch": "eng-1-fix", "source_project_id": 1,
                "target_project_id": 1, "updated_at": "2026-01-02 03:04:05 UTC",
                "action": "open", "url": "https://evil.test/x",
            },
            "changes": {},
        });
        change(&mut j);
        parse(BASE, "merge_request", j.to_string().as_bytes())
    }

    fn unwrap_mr(e: Result<Event, &'static str>) -> PullRequest {
        match e {
            Ok(Event::Pull(p)) => p,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_merge_request_reads_like_a_pull_request_with_gitlabs_addresses() {
        let p = unwrap_mr(mr(|_| {}));
        assert_eq!(
            p.url(),
            "https://gitlab.com/acme/sub/app/-/merge_requests/7"
        );
        assert!(is_external_url(&p.url()));
        assert_eq!(p.title, "ENG-1 fix");
        assert_eq!((p.state, p.from_fork, p.edited), (GIT_OPEN, false, false));
        assert_eq!(p.updated_at, 1_767_323_045_000);
        let draft = unwrap_mr(mr(|j| j["object_attributes"]["draft"] = json!(true)));
        assert_eq!(draft.state, GIT_DRAFT);
        let merged = unwrap_mr(mr(|j| j["object_attributes"]["state"] = json!("merged")));
        assert_eq!(merged.state, GIT_MERGED);
        let fork = unwrap_mr(mr(|j| {
            j["object_attributes"]["source_project_id"] = json!(9)
        }));
        assert!(fork.from_fork);
        let edited = unwrap_mr(mr(|j| {
            j["object_attributes"]["action"] = json!("update");
            j["changes"] = json!({ "title": { "previous": "a", "current": "b" } });
        }));
        assert!(edited.edited);
        assert!(mr(|j| j["project"]["path_with_namespace"] = json!("../x")).is_err());
        assert!(mr(|j| j["object_attributes"]["iid"] = json!(0)).is_err());
    }

    #[test]
    fn a_push_names_its_branch_and_commits() {
        let body = json!({
            "object_kind": "push", "ref": "refs/heads/main",
            "after": "a".repeat(40),
            "project": { "path_with_namespace": "acme/app", "default_branch": "main" },
            "commits": [{ "id": "a".repeat(40), "message": "Fixes ENG-1" }],
        });
        let Ok(Event::Push(p)) = parse(BASE, "push", body.to_string().as_bytes()) else {
            panic!("not a push")
        };
        assert!(p.to_default);
        assert_eq!(
            p.commit_url(&p.commits[0]),
            format!("https://gitlab.com/acme/app/-/commit/{}", "a".repeat(40))
        );
        assert_eq!(p.branch_url(), "https://gitlab.com/acme/app/-/tree/main");
        let deleted = json!({
            "ref": "refs/heads/x", "after": "0".repeat(40),
            "project": { "path_with_namespace": "acme/app" },
        });
        assert!(matches!(
            parse(BASE, "push", deleted.to_string().as_bytes()),
            Ok(Event::Ignored(_))
        ));
    }

    #[test]
    fn a_listed_merge_request_is_never_an_edit() {
        let item = json!({
            "iid": 3, "title": "t", "description": "d", "state": "opened", "draft": false,
            "source_branch": "b", "source_project_id": 1, "target_project_id": 1,
            "updated_at": "2026-01-02T03:04:05.000Z",
        });
        let p = unwrap_mr(listed(BASE, "acme/app", &item));
        assert!(!p.edited);
        assert_eq!(p.number, 3);
    }
}
