//! Where an agent stands on an issue, with its proof (TRK-445), end to end: written over the
//! public API, read back with the issue by a later session and by the web app, one per issue and
//! agent, `https` links only, only one's own, cleared when done.
use crate::support;

use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{server, text};
use sync_server::{AuthCtx, Scopes, transaction};
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn a_later_session_finds_the_step_and_the_proof(pool: PgPool) {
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
    let (_, other) = server::operator::agent_token(st, "acme", "Web bot")
        .await
        .unwrap();
    let body = json!({"workspace": ws, "team": "ENG", "title": "Login"});
    let (s, issue) = srv
        .call(Method::POST, "/api/v1/issues", Some(&agent), Some(body))
        .await;
    assert_eq!(s, 200, "{issue}");
    let path = "/api/v1/issues/ENG-1/checkpoint";
    let put = |token: String, mut body: J| {
        body["workspace"] = json!(ws);
        let srv = &srv;
        async move { srv.call(Method::PUT, path, Some(&token), Some(body)).await }
    };
    let read = |token: String| {
        let srv = &srv;
        async move {
            let path = format!("/api/v1/issues/ENG-1?workspace={ws}");
            let (s, j) = srv.call(Method::GET, &path, Some(&token), None).await;
            assert_eq!(s, 200, "{j}");
            j["checkpoints"].clone()
        }
    };

    // A first one says at least its step.
    let (s, j) = put(agent.clone(), json!({"next": "the tests"})).await;
    assert_eq!(s, 400, "{j}");
    let first = json!({
        "step": "server written", "next": "the web page", "tests": "cargo test: 12 passed",
        "not_verified": "not seen in a browser", "pr_url": "https://github.com/acme/app/pull/7",
        "capture_url": "https://example.test/shot.png",
    });
    let (s, j) = put(agent.clone(), first.clone()).await;
    assert_eq!(s, 200, "{j}");

    // Another session of the same agent reads it back word for word.
    let seen = read(agent.clone()).await;
    for (field, value) in first.as_object().unwrap() {
        assert_eq!(&seen[0][field], value, "{field}");
    }
    assert_eq!(seen[0]["by"]["name"], "Backend bot");
    assert_eq!(seen[0]["by"]["is_agent"], true);

    // What is left out stays, what is sent empty goes, and there is still one.
    let (s, j) = put(
        agent.clone(),
        json!({"step": "web page written", "next": ""}),
    )
    .await;
    assert_eq!(s, 200, "{j}");
    let seen = read(agent.clone()).await;
    assert_eq!(seen.as_array().unwrap().len(), 1);
    assert_eq!(seen[0]["step"], "web page written");
    assert_eq!(seen[0]["next"], "");
    assert_eq!(seen[0]["tests"], "cargo test: 12 passed");

    // Only https links, and nothing without end.
    for bad in [
        json!({"pr_url": "javascript:alert(1)"}),
        json!({"capture_url": "http://example.test/a.png"}),
        json!({"step": "  "}),
        json!({"step": "x".repeat(MAX_CHECKPOINT_STEP + 1)}),
        json!({"tests": "x".repeat(MAX_CHECKPOINT_TEXT + 1)}),
    ] {
        let (s, j) = put(agent.clone(), bad.clone()).await;
        assert_eq!(s, 422, "{bad} {j}");
    }

    // Each has their own.
    let (s, j) = put(other.clone(), json!({"step": "reviewing"})).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["checkpoints"].as_array().unwrap().len(), 2);
    // The web app has both, latest first.
    let issue_id: Uuid = j["checkpoints"][0]["by"]["id"]
        .as_str()
        .and(issue["id"].as_str())
        .expect("the issue id")
        .parse()
        .unwrap();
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
    assert_eq!(detail["checkpoints"][0]["step"], "reviewing", "{detail}");
    assert_eq!(detail["checkpoints"][1]["step"], "web page written");

    // Over sync, nobody writes another's, not even the owner.
    let agent_id: Uuid = text(&seen[0]["by"]["id"]).parse().unwrap();
    let as_owner = AuthCtx {
        user_id: me,
        workspace_id: ws,
        scopes: Scopes::FULL,
        system: false,
        token: None,
    };
    let edit = Op::Update {
        model: ModelKind::IssueCheckpoint,
        id: issue_checkpoint_id(issue_id, agent_id),
        fields: [("step".to_string(), Value::Str("hijacked".into()))].into(),
    };
    let r = st.engine.mutate(&as_owner, transaction(vec![edit])).await;
    assert!(!matches!(r, Ok(ServerMsg::Ack { .. })), "{r:?}");

    // Nor does another member delete it.
    let remove = || Op::Delete {
        model: ModelKind::IssueCheckpoint,
        id: issue_checkpoint_id(issue_id, agent_id),
    };
    let as_other = AuthCtx {
        user_id: text(&j["checkpoints"][0]["by"]["id"]).parse().unwrap(),
        ..as_owner.clone()
    };
    let r = st
        .engine
        .mutate(&as_other, transaction(vec![remove()]))
        .await;
    assert!(!matches!(r, Ok(ServerMsg::Ack { .. })), "{r:?}");

    let (s, j) = srv
        .call(
            Method::DELETE,
            &format!("{path}?workspace={ws}"),
            Some(&other),
            None,
        )
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["checkpoints"].as_array().unwrap().len(), 1);
    let (s, _) = srv
        .call(
            Method::DELETE,
            &format!("{path}?workspace={ws}"),
            Some(&other),
            None,
        )
        .await;
    assert_eq!(s, 404);

    // An admin may.
    let r = st
        .engine
        .mutate(&as_owner, transaction(vec![remove()]))
        .await;
    assert!(matches!(r, Ok(ServerMsg::Ack { .. })), "{r:?}");
    assert_eq!(read(agent.clone()).await, json!([]));
}
