//! Following an issue (TRK-194), end to end: set, muted and cleared over the public API and the
//! web's records, answered by `get_issue` and the issue page, and honoured by My issues,
//! Subscribed. A choice beats the implicit rule both ways; without one, the rule applies again.
use crate::support;

use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{server, text};
use sync_server::Store;
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn a_choice_to_follow_or_mute_an_issue_is_kept_and_read_everywhere(pool: PgPool) {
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
    let (_, agent) = server::operator::agent_token(&srv.state, "acme", "Backend bot")
        .await
        .unwrap();
    // The agent makes the issue, so it follows it and the owner does not.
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
    let path = format!("/api/v1/issues/{issue_id}/subscription");
    let subscribed = |tok: String| {
        let srv = &srv;
        async move {
            let at = format!("/api/v1/issues/{issue_id}?workspace={ws}");
            let (s, j) = srv.call(Method::GET, &at, Some(&tok), None).await;
            assert_eq!(s, 200, "{j}");
            j["subscribed"].clone()
        }
    };
    let web = |method: Method, at: String, body: Option<J>| {
        let srv = &srv;
        let owner = owner.clone();
        async move {
            let mut r = srv
                .http
                .request(method, format!("{}/api/web/workspaces/{ws}{at}", srv.base))
                .header("cookie", format!("tl_session={owner}"))
                .header("x-tracklet-web", "1");
            if let Some(b) = body {
                r = r.json(&b);
            }
            let r = r.send().await.unwrap();
            assert!(r.status().is_success(), "{at}: {}", r.status());
            r.json::<J>().await.unwrap()
        }
    };
    let page = || web(Method::GET, format!("/issues/{issue_id}"), None);
    let followed = || async {
        web(Method::GET, "/issues?subscribed=true".into(), None).await["total"].clone()
    };

    assert_eq!(subscribed(agent.clone()).await, true);
    assert_eq!(subscribed(owner.clone()).await, false);
    assert_eq!(
        page().await["subscription"],
        json!({"subscribed": false, "explicit": false})
    );
    assert_eq!(followed().await, 0);

    // The owner follows it.
    let body = json!({"workspace": ws, "subscribed": true});
    let (s, j) = srv.call(Method::PUT, &path, Some(&owner), Some(body)).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j, json!({"subscribed": true, "explicit": true}));
    assert_eq!(subscribed(owner.clone()).await, true);
    assert_eq!(
        page().await["subscription"],
        json!({"subscribed": true, "explicit": true})
    );
    assert_eq!(followed().await, 1);

    // The web changes its mind through its records, as the issue page does.
    let write = json!({"writes": [{
        "action": "put",
        "model": "issue_subscription",
        "fields": {"user_id": me, "issue_id": issue_id, "subscribed": false},
    }]});
    web(Method::POST, "/records".into(), Some(write)).await;
    let kept = srv
        .state
        .store
        .get(
            ws,
            ModelKind::IssueSubscription,
            issue_subscription_id(me, issue_id),
        )
        .await
        .unwrap()
        .expect("one row, named by its person and issue");
    assert_eq!(kept.get("subscribed"), Some(&Value::Bool(false)));
    assert_eq!(
        page().await["subscription"],
        json!({"subscribed": false, "explicit": true})
    );
    assert_eq!(followed().await, 0);

    // The agent mutes the issue it made, then lets the rule decide again.
    let body = json!({"workspace": ws, "subscribed": false});
    let (s, j) = srv.call(Method::PUT, &path, Some(&agent), Some(body)).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(subscribed(agent.clone()).await, false);
    let clear = format!("{path}?workspace={ws}");
    let (s, j) = srv.call(Method::DELETE, &clear, Some(&agent), None).await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j, json!({"subscribed": true, "explicit": false}));
    let (s, _) = srv.call(Method::DELETE, &clear, Some(&agent), None).await;
    assert_eq!(s, 404);

    // Nothing but the choice travels.
    let body = json!({"workspace": ws, "subscribed": true, "user_id": me});
    let (s, _) = srv.call(Method::PUT, &path, Some(&agent), Some(body)).await;
    assert_eq!(s, 422);
    let missing = format!("/api/v1/issues/{}/subscription", Uuid::now_v7());
    let body = json!({"workspace": ws, "subscribed": true});
    let (s, _) = srv
        .call(Method::PUT, &missing, Some(&agent), Some(body))
        .await;
    assert_eq!(s, 404);
}
