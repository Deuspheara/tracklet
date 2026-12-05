//! The branch an agent works on for an issue (TRK-208), end to end: set, updated and cleared over
//! the public API, one row per issue and person, never a local path, only one's own, and a chip
//! that follows the pull request of the branch as GitHub's links arrive.
use crate::support;

use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{server, text};
use sync_server::Store;
use sync_server::testkit::system_ctx;
use sync_server::{AuthCtx, Scopes, transaction};
use uuid::Uuid;

/// The issue's `branches`, as `GET /api/v1/issues/{id}` answers them, keyed by branch.
fn by_branch(issue: &J) -> Vec<(String, String)> {
    issue["branches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| (text(&b["branch"]), text(&b["chip"])))
        .collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agent_says_where_it_works_and_the_chip_follows_the_pull_request(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let (_, me) = srv.call(Method::GET, "/me", Some(&owner), None).await;
    let me: Uuid = text(&me["id"]).parse().unwrap();
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws: Uuid = text(&ws["id"]).parse().unwrap();
    let st = &srv.state;
    let (_, agent) = server::operator::agent_token(st, "acme", "Backend bot")
        .await
        .unwrap();
    let body = json!({"workspace": ws, "team": "ENG", "title": "Login"});
    let (s, issue) = srv
        .call(Method::POST, "/api/v1/issues", Some(&agent), Some(body))
        .await;
    assert_eq!(s, 200, "{issue}");
    let issue_id: Uuid = issue["id"]
        .as_str()
        .or_else(|| issue["issue"]["id"].as_str())
        .unwrap()
        .parse()
        .unwrap();
    let branch = format!("/api/v1/issues/{issue_id}/branch");
    let read = |tok: String| {
        let srv = &srv;
        async move {
            let path = format!("/api/v1/issues/{issue_id}?workspace={ws}");
            let (s, j) = srv.call(Method::GET, &path, Some(&tok), None).await;
            assert_eq!(s, 200, "{j}");
            j
        }
    };

    // The agent starts work.
    let body = json!({"workspace": ws, "branch": "fix/login", "status": "uncommitted"});
    let (s, j) = srv
        .call(Method::PUT, &branch, Some(&agent), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let first = &j["branches"][0];
    assert_eq!(first["chip"], "uncommitted", "{j}");
    assert_eq!(first["chip_label"], "Uncommitted");
    assert_eq!(first["by"]["name"], "Backend bot");
    assert_eq!(first["by"]["is_agent"], true);
    assert!(first.get("path").is_none());

    // Never a local path, and only names git accepts.
    let body = json!({"workspace": ws, "branch": "fix/login", "path": "/Users/ada/w/fix-login"});
    let (s, _) = srv
        .call(Method::PUT, &branch, Some(&agent), Some(body))
        .await;
    assert_eq!(s, 422, "a path is refused");
    for (bad, why) in [
        (json!({"workspace": ws, "branch": "fix login"}), "branch"),
        (json!({"workspace": ws, "branch": "a..b"}), "branch"),
        (
            json!({"workspace": ws, "branch": "ok", "status": "merged"}),
            "status",
        ),
        (
            json!({"workspace": ws, "branch": "ok", "repository": "a b"}),
            "repository",
        ),
    ] {
        let (s, j) = srv
            .call(Method::PUT, &branch, Some(&agent), Some(bad))
            .await;
        assert_eq!(s, 400, "{j}");
        assert!(text(&j["error"]).contains(why), "{j}");
    }
    let agent_id: Uuid = text(&first["by"]["id"]).parse().unwrap();
    let kept = st
        .store
        .get(
            ws,
            ModelKind::IssueWorkspace,
            issue_workspace_id(issue_id, agent_id),
        )
        .await
        .unwrap()
        .expect("the agent's branch");
    let mut names: Vec<&str> = kept.fields.keys().map(String::as_str).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "branch",
            "created_at",
            "id",
            "issue_id",
            "repo",
            "status",
            "team_id",
            "updated_at",
            "user_id"
        ],
        "no path is kept"
    );

    // Committed, then pushed: still one row of the agent's. The owner works there too.
    for status in ["committed", "pushed"] {
        let body = json!({"workspace": ws, "branch": "fix/login", "status": status});
        let (s, j) = srv
            .call(Method::PUT, &branch, Some(&agent), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
    }
    let body = json!({"workspace": ws, "branch": "web/login-form"});
    let (s, j) = srv
        .call(Method::PUT, &branch, Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let seen = read(agent.clone()).await;
    assert_eq!(
        by_branch(&seen),
        vec![
            ("fix/login".to_string(), "pushed".to_string()),
            ("web/login-form".to_string(), "uncommitted".to_string()),
        ],
        "{seen}"
    );

    // GitHub's links arrive: the pull request of the branch decides the chip.
    let link = |n: u128, kind: i64, state: i64, reference: &str| {
        let source = git_source_id(ws, "acme/app", kind, &n.to_string());
        GitLink {
            id: git_link_id(issue_id, source),
            team_id: team_of(&seen),
            issue_id,
            source_id: source,
            kind,
            repo: "acme/app".into(),
            number: if kind == GIT_PULL_REQUEST {
                n as i64
            } else {
                0
            },
            reference: reference.into(),
            title: "Fix the login".into(),
            url: format!("https://github.com/acme/app/pull/{n}"),
            state,
            closing: false,
            created_at: 1,
            source_updated_at: n as i64,
        }
    };
    let put = |l: GitLink| {
        let st = st.clone();
        async move {
            let op = Op::Insert {
                model: ModelKind::GitLink,
                id: l.id,
                fields: l.to_fields(),
            };
            let r = st
                .engine
                .mutate(&system_ctx(ws, me), transaction(vec![op]))
                .await
                .unwrap();
            assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        }
    };
    put(link(7, GIT_PULL_REQUEST, GIT_OPEN, "other-branch")).await;
    assert_eq!(by_branch(&read(agent.clone()).await)[0].1, "pushed");
    put(link(8, GIT_PULL_REQUEST, GIT_OPEN, "fix/login")).await;
    let seen = read(agent.clone()).await;
    assert_eq!(seen["branches"][0]["chip"], "pr_open", "{seen}");
    assert_eq!(seen["branches"][0]["chip_label"], "PR open");
    assert_eq!(
        seen["branches"][0]["link_url"],
        "https://github.com/acme/app/pull/8"
    );
    let merged = link(8, GIT_PULL_REQUEST, GIT_MERGED, "fix/login");
    let op = Op::Update {
        model: ModelKind::GitLink,
        id: merged.id,
        fields: [("state".to_string(), Value::Int(GIT_MERGED))].into(),
    };
    st.engine
        .mutate(&system_ctx(ws, me), transaction(vec![op]))
        .await
        .unwrap();
    assert_eq!(by_branch(&read(owner.clone()).await)[0].1, "merged");

    // The web issue page (and the phones) read the same.
    let detail: J = srv
        .http
        .get(format!(
            "{}/api/web/workspaces/{ws}/issues/{issue_id}",
            srv.base
        ))
        .header("cookie", format!("tl_session={owner}"))
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(detail["branches"][0]["chip"], "merged", "{detail}");
    assert_eq!(detail["branches"][0]["branch"], "fix/login");
    assert!(detail["branches"][0].get("path").is_none());

    // Over sync, nobody sets another's branch; any member clears a stale one.
    let theirs = issue_workspace_id(issue_id, agent_id);
    let as_owner = AuthCtx {
        user_id: me,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    let edit = Op::Update {
        model: ModelKind::IssueWorkspace,
        id: theirs,
        fields: [("status".to_string(), Value::Int(WORKSPACE_UNCOMMITTED))].into(),
    };
    let r = st.engine.mutate(&as_owner, transaction(vec![edit])).await;
    assert!(
        !matches!(r, Ok(ServerMsg::Ack { .. })),
        "another's branch is not changed: {r:?}"
    );
    let gone = Op::Delete {
        model: ModelKind::IssueWorkspace,
        id: theirs,
    };
    let r = st
        .engine
        .mutate(&as_owner, transaction(vec![gone]))
        .await
        .unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");

    // The owner clears their own; again finds nothing.
    let clear = format!("{branch}?workspace={ws}");
    let (s, j) = srv.call(Method::DELETE, &clear, Some(&owner), None).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["branches"], json!([]));
    let (s, _) = srv.call(Method::DELETE, &clear, Some(&owner), None).await;
    assert_eq!(s, 404);
}

fn team_of(issue: &J) -> Uuid {
    issue["team_id"]
        .as_str()
        .or_else(|| issue["team"]["id"].as_str())
        .expect("the issue's team")
        .parse()
        .unwrap()
}
