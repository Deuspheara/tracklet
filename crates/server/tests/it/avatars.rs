//! How people and projects look (TRK-270), end to end: every person and project reads with a
//! resolved default, a choice made through the web's records replaces it everywhere, going back
//! is deleting the row, and the public API takes an icon and tells it.
use crate::support;

use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use support::{server, text};
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn looks_have_defaults_and_choices_are_kept_and_read_everywhere(pool: PgPool) {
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
            let status = r.status();
            let body = r.json::<J>().await.unwrap_or(J::Null);
            (status.as_u16(), body)
        }
    };
    let (s, project) = srv
        .call(
            Method::POST,
            "/api/v1/projects",
            Some(&agent),
            Some(json!({"workspace": ws, "name": "Mobile", "icon": "rocket-launch"})),
        )
        .await;
    assert_eq!(s, 200, "{project}");
    assert_eq!(project["icon"], "rocket-launch");
    let project_id: Uuid = text(&project["id"]).parse().unwrap();
    // A made-up icon is refused, and so is a project made with one.
    let bad = json!({"workspace": ws, "name": "Other", "icon": "dragon"});
    let (s, _) = srv
        .call(Method::POST, "/api/v1/projects", Some(&agent), Some(bad))
        .await;
    assert_eq!(s, 400);
    let (s, plain) = srv
        .call(
            Method::POST,
            "/api/v1/projects",
            Some(&agent),
            Some(json!({"workspace": ws, "name": "Plain"})),
        )
        .await;
    assert_eq!(s, 200, "{plain}");
    let plain_id: Uuid = text(&plain["id"]).parse().unwrap();
    assert_eq!(plain["icon"], default_project_icon(plain_id));

    // The directory names everyone and every project with a look.
    let (s, dir) = web(Method::GET, "/directory".into(), None).await;
    assert_eq!(s, 200, "{dir}");
    let person = |dir: &J, id: Uuid| {
        dir["users"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["id"] == json!(id))
            .cloned()
            .expect("in the directory")
    };
    let (c, f) = default_avatar(me, false);
    let mine = person(&dir, me);
    assert_eq!(mine["avatar"]["character"], c);
    assert_eq!(mine["avatar"]["face"], f);
    assert_eq!(mine["avatar"]["color"], mine["color"]);
    let robots: Vec<&J> = dir["users"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["is_agent"] == true)
        .collect();
    assert!(!robots.is_empty());
    assert!(robots.iter().all(|u| u["avatar"]["character"] == "robot"));
    let listed = |dir: &J, id: Uuid| {
        dir["projects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == json!(id))
            .map(|p| p["icon"].clone())
    };
    assert_eq!(listed(&dir, project_id), Some(json!("rocket-launch")));
    assert_eq!(
        listed(&dir, plain_id),
        Some(json!(default_project_icon(plain_id)))
    );

    // The web picks a companion, and the whole workspace sees it.
    let pick = |character: &str, face: &str| {
        json!({"writes": [{"action": "put", "model": "user_avatar",
            "fields": {"user_id": me, "character": character, "face": face}}]})
    };
    let (s, j) = web(Method::POST, "/records".into(), Some(pick("ghost", "owl"))).await;
    assert_eq!(s, 200, "{j}");
    let (_, dir) = web(Method::GET, "/directory".into(), None).await;
    assert_eq!(person(&dir, me)["avatar"]["character"], "ghost");
    assert_eq!(person(&dir, me)["avatar"]["face"], "owl");
    // A second pick changes it; an unknown one is refused and changes nothing.
    let (s, _) = web(Method::POST, "/records".into(), Some(pick("cat", "wink"))).await;
    assert_eq!(s, 200);
    let (s, _) = web(
        Method::POST,
        "/records".into(),
        Some(pick("dragon", "wink")),
    )
    .await;
    assert!(s >= 400, "{s}");
    let (_, dir) = web(Method::GET, "/directory".into(), None).await;
    assert_eq!(person(&dir, me)["avatar"]["character"], "cat");
    // Going back to the default is deleting the row.
    let reset = json!({"writes": [{"action": "delete", "model": "user_avatar",
        "fields": {"user_id": me}}]});
    let (s, j) = web(Method::POST, "/records".into(), Some(reset)).await;
    assert_eq!(s, 200, "{j}");
    let (_, dir) = web(Method::GET, "/directory".into(), None).await;
    assert_eq!(person(&dir, me)["avatar"]["character"], c);

    // A project's icon through the records, then through the API, and in the project list.
    let set = json!({"writes": [{"action": "put", "model": "project_icon",
        "fields": {"project_id": plain_id, "icon": "lock"}}]});
    let (s, j) = web(Method::POST, "/records".into(), Some(set)).await;
    assert_eq!(s, 200, "{j}");
    let (_, list) = web(Method::GET, "/projects".into(), None).await;
    let icon_in_list = |list: &J, id: Uuid| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == json!(id))
            .map(|p| p["icon"].clone())
    };
    assert_eq!(icon_in_list(&list, plain_id), Some(json!("lock")));
    let patch = json!({"workspace": ws, "icon": "star"});
    let path = format!("/api/v1/projects/{plain_id}");
    let (s, j) = srv
        .call(Method::PATCH, &path, Some(&agent), Some(patch))
        .await;
    assert_eq!(s, 200, "{j}");
    assert_eq!(j["icon"], "star");
    let patch = json!({"workspace": ws, "icon": "nope"});
    let (s, _) = srv
        .call(Method::PATCH, &path, Some(&agent), Some(patch))
        .await;
    assert_eq!(s, 400);
    let (_, list) = web(Method::GET, "/projects".into(), None).await;
    assert_eq!(icon_in_list(&list, plain_id), Some(json!("star")));
    let (s, v1) = srv
        .call(
            Method::GET,
            &format!("/api/v1/projects?workspace={ws}"),
            Some(&agent),
            None,
        )
        .await;
    assert_eq!(s, 200, "{v1}");
    assert!(
        v1["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == json!(plain_id) && p["icon"] == "star")
    );

    // The members of the public API carry the look too, an agent as a robot.
    let (s, m) = srv
        .call(
            Method::GET,
            &format!("/api/v1/members?workspace={ws}"),
            Some(&agent),
            None,
        )
        .await;
    assert_eq!(s, 200, "{m}");
    let members = m["members"].as_array().unwrap();
    assert!(members.iter().all(|u| u["avatar"]["color"].is_string()));
    assert!(
        members
            .iter()
            .filter(|u| u["is_agent"] == true)
            .all(|u| u["avatar"]["character"] == "robot")
    );
}
