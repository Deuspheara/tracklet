//! What changed in a project (TRK-210), end to end over `GET /api/v1/projects/{id}/changes`:
//! every kind of change in the window and nothing before it, grouped by issue with a summary and
//! who did what; an issue moved out still told; a guest and a member of one team see only that
//! team's issues, in the counts too; times read in every form, and refused past 30 days.
use crate::support;

use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::*;
use sync_server::{testkit::system_ctx, transaction};
use uuid::Uuid;

async fn ok(srv: &Srv, method: Method, path: &str, token: &str, body: Option<J>) -> J {
    let (status, answer) = srv.call(method.clone(), path, Some(token), body).await;
    assert_eq!(status, 200, "{method} {path}: {answer}");
    answer
}

async fn sign_in(srv: &Srv, email: &str) -> String {
    let (status, body) = srv
        .call(
            Method::POST,
            "/auth/dev-login",
            None,
            Some(json!({ "email": email })),
        )
        .await;
    assert_eq!(status, 200, "{body}");
    text(&body["session_token"])
}

async fn join(srv: &Srv, ws: &str, team: &str, owner: &str, email: &str, role: i64) -> String {
    let invited = ok(
        srv,
        Method::POST,
        &format!("/workspaces/{ws}/invitations"),
        owner,
        Some(json!({ "email": email, "role": role, "team_id": team })),
    )
    .await;
    let session = sign_in(srv, email).await;
    ok(
        srv,
        Method::POST,
        "/invitations/accept",
        &session,
        Some(json!({ "token": invited["token"] })),
    )
    .await;
    session
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// The answer's issues by identifier, each with the kinds of its changes in order.
fn kinds(answer: &J) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = answer["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            let kinds = i["changes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| text(&c["kind"]))
                .collect();
            (text(&i["identifier"]), kinds)
        })
        .collect();
    out.sort();
    out
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_project_tells_what_changed_to_each_as_they_may_read_it(pool: PgPool) {
    let (srv, _mail) = server(pool, |c| c.dev_auth = true).await;
    let ada = sign_in(&srv, "ada@changes.test").await;
    let made = ok(
        &srv,
        Method::POST,
        "/workspaces",
        &ada,
        Some(json!({ "name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG" })),
    )
    .await;
    let (ws, eng) = (text(&made["id"]), text(&made["team_id"]));
    let made = srv
        .http
        .post(format!("{}/api/web/workspaces/{ws}/teams", srv.base))
        .header("cookie", format!("tl_session={ada}"))
        .header("x-tracklet-web", "1")
        .json(&json!({"name": "Ops", "key": "OPS"}))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
    let (_, agent) = server::operator::agent_token(&srv.state, "acme", "Release bot")
        .await
        .unwrap();
    let body = json!({"workspace": ws, "name": "Launch"});
    ok(&srv, Method::POST, "/api/v1/projects", &ada, Some(body)).await;
    let issue = |team: &str, title: &str| {
        json!({"workspace": ws, "team": team, "title": title, "project": "Launch",
            "description": "Spec."})
    };
    for (team, title) in [("ENG", "Login"), ("ENG", "Old one"), ("OPS", "Pager")] {
        ok(
            &srv,
            Method::POST,
            "/api/v1/issues",
            &ada,
            Some(issue(team, title)),
        )
        .await;
    }
    let body = json!({"workspace": ws, "body": "Before the window."});
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues/ENG-1/comments",
        &ada,
        Some(body),
    )
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let since = now_ms();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    // In the window: the agent works ENG-1 through, Ada comments at length, ENG-2 leaves the
    // project, ENG-3 is new, Ops gets a comment.
    let update = |body: J| {
        let mut body = body;
        body["workspace"] = json!(ws);
        body
    };
    for state in ["In Progress", "Done"] {
        let body = update(json!({"state": state}));
        ok(
            &srv,
            Method::PATCH,
            "/api/v1/issues/ENG-1",
            &agent,
            Some(body),
        )
        .await;
    }
    let body = update(json!({"description": "Spec, with Safari 17."}));
    ok(
        &srv,
        Method::PATCH,
        "/api/v1/issues/ENG-1",
        &agent,
        Some(body),
    )
    .await;
    let body = update(json!({"branch": "fix/login", "status": "pushed"}));
    ok(
        &srv,
        Method::PUT,
        "/api/v1/issues/ENG-1/branch",
        &agent,
        Some(body),
    )
    .await;
    let long = "word ".repeat(60);
    let body = update(json!({"body": long}));
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues/ENG-1/comments",
        &ada,
        Some(body),
    )
    .await;
    let body = update(json!({"project": "none"}));
    ok(
        &srv,
        Method::PATCH,
        "/api/v1/issues/ENG-2",
        &ada,
        Some(body),
    )
    .await;
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues",
        &ada,
        Some(issue("ENG", "New one")),
    )
    .await;
    let body = update(json!({"body": "Paged twice."}));
    ok(
        &srv,
        Method::POST,
        "/api/v1/issues/OPS-1/comments",
        &ada,
        Some(body),
    )
    .await;
    // GitHub merges the pull request of the branch.
    let read = ok(
        &srv,
        Method::GET,
        &format!("/api/v1/issues/ENG-1?workspace={ws}"),
        &ada,
        None,
    )
    .await;
    let issue_id: Uuid = text(&read["id"]).parse().unwrap();
    let ws_id: Uuid = ws.parse().unwrap();
    let me: Uuid = text(&ok(&srv, Method::GET, "/me", &ada, None).await["id"])
        .parse()
        .unwrap();
    let source = git_source_id(ws_id, "acme/app", GIT_PULL_REQUEST, "8");
    let link = GitLink {
        id: git_link_id(issue_id, source),
        team_id: eng.parse().unwrap(),
        issue_id,
        source_id: source,
        kind: GIT_PULL_REQUEST,
        repo: "acme/app".into(),
        number: 8,
        reference: "fix/login".into(),
        title: "Fix the login".into(),
        url: "https://github.com/acme/app/pull/8".into(),
        state: GIT_MERGED,
        closing: true,
        created_at: now_ms(),
        source_updated_at: now_ms(),
    };
    let op = Op::Insert {
        model: ModelKind::GitLink,
        id: link.id,
        fields: link.to_fields(),
    };
    let r = srv
        .state
        .engine
        .mutate(&system_ctx(ws_id, me), transaction(vec![op]))
        .await
        .unwrap();
    assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");

    let changes =
        |since: String| format!("/api/v1/projects/Launch/changes?workspace={ws}&since={since}");
    let seen = ok(&srv, Method::GET, &changes(since.to_string()), &ada, None).await;
    assert_eq!(
        kinds(&seen),
        vec![
            (
                "ENG-1".to_string(),
                vec![
                    "state".to_string(),
                    "closed".into(),
                    "description".into(),
                    "branch".into(),
                    "comment".into(),
                    "pull_request".into(),
                ]
            ),
            ("ENG-2".into(), vec!["left_project".into()]),
            ("ENG-3".into(), vec!["created".into()]),
            ("OPS-1".into(), vec!["comment".into()]),
        ],
        "{seen}"
    );
    assert_eq!(
        seen["summary"],
        json!({"issues": 4, "created": 1, "closed": 1, "reopened": 0, "comments": 2,
            "description_edits": 1, "pull_requests_merged": 1}),
    );
    let eng1 = seen["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["identifier"] == "ENG-1")
        .unwrap();
    let change = |kind: &str| {
        eng1["changes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["kind"] == kind)
            .unwrap()
            .clone()
    };
    assert_eq!(change("closed")["to"], "Done");
    assert_eq!(change("closed")["by"]["name"], "Release bot");
    assert_eq!(change("closed")["by"]["is_agent"], true);
    let comment = text(&change("comment")["text"]);
    assert_eq!(comment.chars().count(), 161, "160 and an ellipsis");
    assert!(comment.ends_with('…'));
    assert_eq!(change("description")["version"], 2);
    assert_eq!(change("branch")["status"], "pushed");
    let pr = change("pull_request");
    assert_eq!(
        (pr["state"].clone(), pr["via"].clone()),
        (json!("merged"), json!("github"))
    );
    assert_eq!(pr["by"]["name"], "GitHub");
    let eng2 = seen["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["identifier"] == "ENG-2")
        .unwrap();
    assert_eq!(eng2["in_project"], false);
    let people: Vec<String> = seen["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| text(&p["name"]))
        .collect();
    assert!(people.contains(&"Release bot".to_string()), "{people:?}");
    assert_eq!(seen["truncated"], false);

    // Without a time: the last 24 hours, the comment before the window included.
    let day = ok(
        &srv,
        Method::GET,
        &format!("/api/v1/projects/Launch/changes?workspace={ws}"),
        &ada,
        None,
    )
    .await;
    assert_eq!(day["summary"]["comments"], 3, "{day}");
    assert_eq!(day["summary"]["created"], 4);

    // A guest of Eng, and a member of Eng only, never see Ops: not its issue, not its comment.
    let gil = join(&srv, &ws, &eng, &ada, "gil@changes.test", ROLE_GUEST).await;
    let carl = join(&srv, &ws, &eng, &ada, "carl@changes.test", ROLE_MEMBER).await;
    for reader in [&gil, &carl] {
        let theirs = ok(&srv, Method::GET, &changes(since.to_string()), reader, None).await;
        let ids: Vec<String> = kinds(&theirs).into_iter().map(|k| k.0).collect();
        assert_eq!(ids, ["ENG-1", "ENG-2", "ENG-3"], "{theirs}");
        assert_eq!(theirs["summary"]["comments"], 1);
        assert_eq!(theirs["summary"]["issues"], 3);
    }

    // Times in other forms; too far back, or not a time, is refused.
    let at = |since: &str| changes(since.to_string());
    ok(&srv, Method::GET, &at("7d"), &agent, None).await;
    let today = ok(&srv, Method::GET, &at("24h"), &agent, None).await;
    assert_eq!(today["summary"]["created"], 4, "{today}");
    let ten_days_ago = now_ms() - 10 * 86_400_000;
    let (y, m, d) = model::recurrence::civil_date(ten_days_ago.div_euclid(86_400_000));
    let iso = format!("{y}-{m:02}-{d:02}");
    ok(&srv, Method::GET, &at(&iso), &agent, None).await;
    ok(
        &srv,
        Method::GET,
        &at(&format!("{iso}T08:30Z")),
        &agent,
        None,
    )
    .await;
    for (bad, why) in [("31d", "30 days"), ("yesterday", "since")] {
        let (s, j) = srv.call(Method::GET, &at(bad), Some(&ada), None).await;
        assert_eq!(s, 400, "{bad}: {j}");
        assert!(text(&j["error"]).contains(why), "{j}");
    }
    let (s, _) = srv
        .call(
            Method::GET,
            &format!("/api/v1/projects/Nope/changes?workspace={ws}"),
            Some(&ada),
            None,
        )
        .await;
    assert_eq!(s, 400);
}
