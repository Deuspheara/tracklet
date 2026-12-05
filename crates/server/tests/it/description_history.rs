//! The history of issue descriptions (TRK-209), end to end: versions written as an agent and a
//! person edit, listed and read with their diff over the public API and on the web issue page,
//! read by a guest, and kept under "Deleted user" when their author is erased.
use crate::support;

use reqwest::Method;
use serde_json::{Value as J, json};
use server::operator::erase_account;
use sqlx::PgPool;
use support::*;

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

async fn web(srv: &Srv, path: &str, session: &str) -> J {
    let r = srv
        .http
        .get(format!("{}/api/web/workspaces{path}", srv.base))
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "{path}");
    r.json().await.unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn edits_are_kept_listed_and_compared(pool: PgPool) {
    let (srv, _mail) = server(pool, |c| c.dev_auth = true).await;
    let ada = sign_in(&srv, "ada@history.test").await;
    let made = ok(
        &srv,
        Method::POST,
        "/workspaces",
        &ada,
        Some(json!({ "name": "Acme", "slug": "acme", "team_name": "Eng", "team_key": "ENG" })),
    )
    .await;
    let (ws, team) = (text(&made["id"]), text(&made["team_id"]));
    let (_, agent) = server::operator::agent_token(&srv.state, "acme", "Spec bot")
        .await
        .unwrap();
    let body = json!({"workspace": ws, "team": "ENG", "title": "Login",
        "description": "Users cannot sign in.\n\nSteps unknown."});
    ok(&srv, Method::POST, "/api/v1/issues", &ada, Some(body)).await;
    let issue = format!("/api/v1/issues/ENG-1?workspace={ws}");
    let versions = format!("/api/v1/issues/ENG-1/description-versions?workspace={ws}");
    assert_eq!(
        ok(&srv, Method::GET, &versions, &ada, None).await["versions"],
        json!([]),
        "never edited"
    );

    // The agent edits twice in a row: one version of its own, after Ada's original.
    for text in [
        "Users cannot sign in on Safari.\n\nSteps unknown.",
        "Users cannot sign in on Safari 17.\n\nSteps: open /login.",
    ] {
        let body = json!({"workspace": ws, "description": text});
        ok(
            &srv,
            Method::PATCH,
            "/api/v1/issues/ENG-1",
            &agent,
            Some(body),
        )
        .await;
    }
    let list = ok(&srv, Method::GET, &versions, &ada, None).await;
    let list = list["versions"].as_array().unwrap().clone();
    assert_eq!(list.len(), 2, "{list:?}");
    assert_eq!(list[0]["number"], 2, "newest first");
    assert_eq!(list[0]["by"]["name"], "Spec bot");
    assert_eq!(list[0]["by"]["is_agent"], true);
    assert_eq!(
        (list[0]["added"].clone(), list[0]["removed"].clone()),
        (json!(2), json!(2))
    );
    assert_eq!(list[1]["number"], 1);
    assert_eq!(list[1]["by"]["is_agent"], false);
    assert_eq!(
        ok(&srv, Method::GET, &issue, &ada, None).await["description_versions"],
        2
    );

    // One version: its text and what changed from the one before.
    let one = |v: &str| format!("/api/v1/issues/ENG-1/description-versions/{v}?workspace={ws}");
    let latest = ok(&srv, Method::GET, &one("latest"), &agent, None).await;
    assert_eq!(latest["number"], 2);
    assert_eq!(
        text(&latest["text"]),
        "Users cannot sign in on Safari 17.\n\nSteps: open /login."
    );
    let diff = text(&latest["diff"]);
    assert!(diff.contains("-Users cannot sign in.\n"), "{diff}");
    assert!(
        diff.contains("+Users cannot sign in on Safari 17.\n"),
        "{diff}"
    );
    assert!(diff.contains("+Steps: open /login.\n"), "{diff}");
    let first = ok(&srv, Method::GET, &one("1"), &agent, None).await;
    assert!(text(&first["diff"]).starts_with("@@ -0,0 +1,"));
    let by_id = ok(&srv, Method::GET, &one(&text(&list[1]["id"])), &agent, None).await;
    assert_eq!(by_id["number"], 1);
    for missing in ["3", "0", "nope"] {
        let (s, _) = srv.call(Method::GET, &one(missing), Some(&ada), None).await;
        assert_eq!(s, 404, "{missing}");
    }

    // The web issue page lists them and draws the change.
    let detail = web(&srv, &format!("/{ws}/issues/ENG-1"), &ada).await;
    let listed = detail["description_versions"].as_array().unwrap();
    assert_eq!(listed.len(), 2, "{detail}");
    assert_eq!(listed[0]["author_name"], "Spec bot");
    assert_eq!(listed[0]["added"], 2);
    let id = text(&listed[0]["id"]);
    let shown = web(
        &srv,
        &format!("/{ws}/issues/ENG-1/description-versions/{id}"),
        &ada,
    )
    .await;
    assert_eq!(shown["version"]["number"], 2);
    let lines: Vec<(String, String)> = shown["hunks"][0]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (text(&l["change"]), text(&l["text"])))
        .collect();
    assert!(lines.contains(&("removed".into(), "Users cannot sign in.".into())));
    assert!(lines.contains(&("added".into(), "Steps: open /login.".into())));
    assert!(lines.contains(&("kept".into(), String::new())), "{lines:?}");

    // A guest of the team reads them as they read the issue.
    let gil = join(&srv, &ws, &team, &ada, "gil@history.test", 0).await;
    let seen = ok(&srv, Method::GET, &versions, &gil, None).await;
    assert_eq!(seen["versions"].as_array().unwrap().len(), 2);

    // Someone erased: their version stays, under "Deleted user".
    let eve = join(&srv, &ws, &team, &ada, "eve@history.test", 1).await;
    let body = json!({"workspace": ws, "description": "Safari 17 only."});
    ok(
        &srv,
        Method::PATCH,
        "/api/v1/issues/ENG-1",
        &eve,
        Some(body),
    )
    .await;
    erase_account(&srv.state, "eve@history.test", true)
        .await
        .unwrap();
    let list = ok(&srv, Method::GET, &versions, &ada, None).await;
    let newest = &list["versions"][0];
    assert_eq!(list["versions"].as_array().unwrap().len(), 3, "{list}");
    assert_eq!(newest["by"]["name"], "Deleted user", "{list}");
    let kept = ok(&srv, Method::GET, &one("latest"), &ada, None).await;
    assert_eq!(text(&kept["text"]), "Safari 17 only.");
    let detail = web(&srv, &format!("/{ws}/issues/ENG-1"), &ada).await;
    assert_eq!(
        detail["description_versions"][0]["author_name"],
        "Deleted user"
    );
}
