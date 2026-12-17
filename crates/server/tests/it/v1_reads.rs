//! What `/api/v1` answers from the workspace copy held in memory: only the caller's teams, every
//! write made before the call, and comments oldest first.
use crate::support;

use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{server, text};

#[sqlx::test(migrations = "../../migrations")]
async fn reads_show_only_my_teams_and_every_earlier_write(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let (eng, ws) = (text(&ws["team_id"]), text(&ws["id"]));
    let made = srv
        .http
        .post(format!("{}/api/web/workspaces/{ws}/teams", srv.base))
        .header("cookie", format!("tl_session={owner}"))
        .header("x-tracklet-web", "1")
        .json(&json!({"name": "Ops", "key": "OPS"}))
        .send()
        .await
        .unwrap();
    assert_eq!(made.status(), 200);
    let path = format!("/workspaces/{ws}/agents");
    let body = json!({"name": "bot", "team_ids": [eng]});
    let (s, agent) = srv
        .call(Method::POST, &path, Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{agent}");
    let agent = text(&agent["token"]);

    let call = async |method: Method, path: String, token: &str, body: Option<J>| {
        srv.call(method, &path, Some(token), body).await
    };
    for team in ["ENG", "OPS"] {
        let body = json!({"workspace": ws, "team": team, "title": "rotate the keys"});
        let (s, j) = call(Method::POST, "/api/v1/issues".into(), &owner, Some(body)).await;
        assert_eq!(s, 200, "{j}");
    }
    let read = |id: &str| format!("/api/v1/issues/{id}?workspace={ws}");
    let search = format!("/api/v1/issues?workspace={ws}&q=rotate");

    // The other team's issue is not there for a key limited to one team.
    let (s, j) = call(Method::GET, read("OPS-1"), &agent, None).await;
    assert_eq!(s, 404, "{j}");
    let (s, j) = call(Method::GET, search.clone(), &agent, None).await;
    assert_eq!((s, j["total"].as_i64()), (200, Some(1)), "{j}");
    let (_, j) = call(Method::GET, search, &owner, None).await;
    assert_eq!(j["total"].as_i64(), Some(2), "{j}");

    // A read right after a write shows it.
    let bodies = ["first", "second", "third"];
    for (n, body) in bodies.iter().enumerate() {
        let path = "/api/v1/issues/ENG-1/comments".to_string();
        let (s, j) = call(Method::POST, path, &agent, Some(json!({ "body": body }))).await;
        assert_eq!(s, 200, "{j}");
        let (s, j) = call(Method::GET, read("ENG-1"), &agent, None).await;
        assert_eq!(s, 200, "{j}");
        let shown: Vec<&str> = j["comments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["body"].as_str().unwrap().trim())
            .collect();
        assert_eq!(shown, bodies[..=n], "{j}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_list_is_newest_first_and_a_limit_keeps_the_newest(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    let ws = text(&ws["id"]);
    for title in ["first", "second", "third"] {
        let body = json!({"workspace": ws, "team": "ENG", "title": title});
        let (s, j) = srv
            .call(Method::POST, "/api/v1/issues", Some(&owner), Some(body))
            .await;
        assert_eq!(s, 200, "{j}");
    }
    let path = format!("/api/v1/issues?workspace={ws}&limit=2");
    let (s, j) = srv.call(Method::GET, &path, Some(&owner), None).await;
    assert_eq!((s, j["total"].as_i64()), (200, Some(3)), "{j}");
    let titles: Vec<&str> = j["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["third", "second"], "{j}");
}
