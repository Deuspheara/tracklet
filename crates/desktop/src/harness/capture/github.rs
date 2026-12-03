//! `--route issue --state github[-activity]`: the open issue as a delivery from GitHub leaves it, with a
//! merged and an open pull request, a branch, a commit and their activity; `gitlab[-activity]`: the
//! same from GitLab (`ExternalLink`, ADR 0031), with a merge request beside a GitHub pull request.
//!
//! Owns: `linked_issue`, `gitlab_issue`. Called from `issue_states`. Not allowed: window creation or saving.
use crate::app::Tracklet;
use crate::data::display_now_ms;
use gpui::Window;
use model::*;
use uuid::Uuid;

/// One link: kind, state, repository, number, branch or commit id, title.
type Link = (i64, i64, &'static str, i64, &'static str, &'static str);

const LINKS: [Link; 4] = [
    (
        GIT_PULL_REQUEST,
        GIT_OPEN,
        "acme/app",
        214,
        "ada/eng-1-retry-queue",
        "Retry failed uploads from a persistent queue",
    ),
    (
        GIT_PULL_REQUEST,
        GIT_MERGED,
        "acme/infrastructure",
        98,
        "ada/eng-1-bucket-policy",
        "Allow resumable uploads in the bucket policy, with a very long title that has to give way",
    ),
    (
        GIT_BRANCH,
        GIT_OPEN,
        "acme/docs",
        0,
        "ada/eng-1-docs",
        "ada/eng-1-docs",
    ),
    (
        GIT_COMMIT,
        GIT_MERGED,
        "acme/app",
        0,
        "9fceb02d0ae598e95dc970b74767f19372d61af8",
        "Cover the retry queue with a restart test",
    ),
];

fn op<E: Entity>(row: &E) -> protocol::Op {
    protocol::Op::Insert {
        model: E::META.kind,
        id: row.id(),
        fields: row.to_fields(),
    }
}

/// Give issue `open` its links and what GitHub did to it.
pub(super) fn linked_issue(
    t: &mut Tracklet,
    open: Uuid,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    window.focus(&t.focus, cx);
    let (ws, team) = t.sync.with_core(|c| {
        let team = c
            .pool
            .get(ModelKind::Issue, open)
            .and_then(|r| r.id_field("team_id"));
        (c.workspace_id, team.unwrap_or_default())
    });
    let now = display_now_ms();
    let mut ops = vec![];
    for (at, (kind, state, repo, number, reference, title)) in LINKS.into_iter().enumerate() {
        let source = git_source_id(ws, repo, kind, &format!("{number}{reference}"));
        let url = match kind {
            GIT_PULL_REQUEST => format!("https://github.com/{repo}/pull/{number}"),
            GIT_BRANCH => format!("https://github.com/{repo}/tree/{reference}"),
            _ => format!("https://github.com/{repo}/commit/{reference}"),
        };
        ops.push(op(&GitLink {
            id: git_link_id(open, source),
            team_id: team,
            issue_id: open,
            source_id: source,
            kind,
            repo: repo.into(),
            number,
            reference: reference.into(),
            title: title.into(),
            url,
            state,
            closing: true,
            created_at: now - at as i64,
            source_updated_at: now,
        }));
    }
    let entries = [
        ("linked", "pull request acme/app#214", 6),
        ("merged", "pull request acme/infrastructure#98", 3),
    ];
    for (i, (event, label, minutes)) in entries.into_iter().enumerate() {
        ops.push(op(&IssueHistory {
            id: Uuid::from_u128(0x6717 + i as u128),
            team_id: team,
            issue_id: open,
            actor_id: github_actor_id(ws),
            field: GIT_HISTORY_FIELD.into(),
            from_value: Some(event.into()),
            to_value: Some(label.into()),
            created_at: now - minutes * 60_000,
        }));
    }
    t.mutate(ops, cx);
}

/// Give issue `open` GitLab's merge requests and commit, one GitHub pull request, and what GitLab
/// did to it.
pub(super) fn gitlab_issue(
    t: &mut Tracklet,
    open: Uuid,
    window: &mut Window,
    cx: &mut gpui::Context<Tracklet>,
) {
    window.focus(&t.focus, cx);
    let (ws, team) = t.sync.with_core(|c| {
        let team = c
            .pool
            .get(ModelKind::Issue, open)
            .and_then(|r| r.id_field("team_id"));
        (c.workspace_id, team.unwrap_or_default())
    });
    let now = display_now_ms();
    let links: [Link; 3] = [
        (
            GIT_PULL_REQUEST,
            GIT_DRAFT,
            "acme/platform/api",
            57,
            "ada/eng-1-upload-limits",
            "Raise the upload limits for large attachments",
        ),
        (
            GIT_PULL_REQUEST,
            GIT_MERGED,
            "acme/platform/web",
            112,
            "ada/eng-1-retry-banner",
            "Show a banner while uploads retry",
        ),
        (
            GIT_COMMIT,
            GIT_MERGED,
            "acme/platform/api",
            0,
            "2b1c4e9d7f0a8b3c6d5e4f3a2b1c0d9e8f7a6b5c",
            "Keep partial uploads for a day",
        ),
    ];
    let mut ops = vec![];
    for (at, (kind, state, repo, number, reference, title)) in links.into_iter().enumerate() {
        let source = external_source_id(ws, "gitlab", repo, kind, &format!("{number}{reference}"));
        let url = match kind {
            GIT_PULL_REQUEST => format!("https://gitlab.com/{repo}/-/merge_requests/{number}"),
            _ => format!("https://gitlab.com/{repo}/-/commit/{reference}"),
        };
        ops.push(op(&ExternalLink {
            id: external_link_id(open, source),
            team_id: team,
            issue_id: open,
            source_id: source,
            provider: "gitlab".into(),
            kind,
            repo: repo.into(),
            number,
            reference: reference.into(),
            title: title.into(),
            url,
            state,
            closing: true,
            created_at: now - at as i64,
            source_updated_at: now,
        }));
    }
    let (kind, state, repo, number, reference, title) = LINKS[0];
    let source = git_source_id(ws, repo, kind, &format!("{number}{reference}"));
    ops.push(op(&GitLink {
        id: git_link_id(open, source),
        team_id: team,
        issue_id: open,
        source_id: source,
        kind,
        repo: repo.into(),
        number,
        reference: reference.into(),
        title: title.into(),
        url: format!("https://github.com/{repo}/pull/{number}"),
        state,
        closing: true,
        created_at: now - 10,
        source_updated_at: now,
    }));
    let entries = [
        ("linked", "merge request acme/platform/api!57", 6),
        ("merged", "merge request acme/platform/web!112", 3),
    ];
    for (i, (event, label, minutes)) in entries.into_iter().enumerate() {
        ops.push(op(&IssueHistory {
            id: Uuid::from_u128(0x6a17 + i as u128),
            team_id: team,
            issue_id: open,
            actor_id: connector_actor_id(ws, "gitlab"),
            field: EXTERNAL_HISTORY_FIELD.into(),
            from_value: Some(event.into()),
            to_value: Some(label.into()),
            created_at: now - minutes * 60_000,
        }));
    }
    t.mutate(ops, cx);
}
