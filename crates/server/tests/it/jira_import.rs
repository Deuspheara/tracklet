//! Jira imports started from the apps (ADR 0031), against a stand-in Jira: a project imported
//! twice brings nothing twice; the export file works the same; the site's address passes the
//! private-address check; the token is never stored; only admins signed in may start one.
use crate::support;

use axum::extract::Query;
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use std::collections::HashMap;
use support::{Srv, server, text};
use sync_server::Store;
use uuid::Uuid;

const TOKEN: &str = "jira-api-token-never-kept";

/// A Jira Cloud site with project ENG: three issues over two pages, one a child.
async fn fake_jira() -> String {
    let issue = |id: u32, key: &str, status: &str, category: &str, parent: Option<&str>| {
        json!({
            "id": id.to_string(), "key": key,
            "fields": {
                "summary": format!("Issue {key}"), "description": "From Jira",
                "status": { "name": status, "statusCategory": { "key": category } },
                "priority": { "name": "High" }, "labels": ["backend"],
                "assignee": { "accountId": "acc-1", "displayName": "Ada Jira" },
                "reporter": { "accountId": "acc-2", "displayName": "Bob Jira" },
                "created": "2026-01-02T10:00:00.000+0100",
                "duedate": null,
                "parent": parent.map(|p| json!({ "id": p })),
                "comment": { "comments": [{
                    "id": format!("c{id}"), "body": "A comment",
                    "author": { "accountId": "acc-2", "displayName": "Bob Jira" },
                    "created": "2026-01-03T10:00:00.000+0000",
                }]},
            }
        })
    };
    let first = vec![
        issue(101, "ENG-1", "To Do", "new", None),
        issue(102, "ENG-2", "In Progress", "indeterminate", Some("101")),
    ];
    let second = vec![issue(103, "ENG-3", "Done", "done", None)];
    let app = Router::new()
        .route(
            "/rest/api/2/project/ENG",
            get(|h: HeaderMap| async move {
                let ok = h["authorization"].to_str().unwrap().starts_with("Basic ");
                assert!(ok);
                Json(json!({ "key": "ENG", "name": "Engineering" }))
            }),
        )
        .route(
            "/rest/api/2/search/jql",
            get(move |q: Query<HashMap<String, String>>| async move {
                assert!(q["jql"].contains("project = \"ENG\""));
                Json(match q.get("nextPageToken").map(String::as_str) {
                    None => json!({ "issues": first, "nextPageToken": "p2", "isLast": false }),
                    _ => json!({ "issues": second, "isLast": true }),
                })
            }),
        );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    url
}

struct Rig {
    srv: Srv,
    mail: support::Mailbox,
    owner: String,
    ws: Uuid,
}

async fn rig(pool: PgPool, allow_private: bool) -> Rig {
    let (srv, mail) = server(pool, |c| c.import_allow_private = allow_private).await;
    let owner = srv.sign_in(&mail, "ada@example.test").await;
    let body = json!({"name": "Acme", "slug": "acme", "team_name": "Web", "team_key": "WEB"});
    let (s, ws) = srv
        .call(Method::POST, "/workspaces", Some(&owner), Some(body))
        .await;
    assert_eq!(s, 200, "{ws}");
    Rig {
        ws: text(&ws["id"]).parse().unwrap(),
        srv,
        mail,
        owner,
    }
}

impl Rig {
    async fn start(&self, body: J) -> (u16, J) {
        let path = format!("/workspaces/{}/imports/jira", self.ws);
        self.srv
            .call(Method::POST, &path, Some(&self.owner), Some(body))
            .await
    }

    /// Follow run `id` until it ends.
    async fn finished(&self, id: &str) -> J {
        let path = format!("/workspaces/{}/imports/{id}", self.ws);
        for _ in 0..200 {
            let (s, run) = self
                .srv
                .call(Method::GET, &path, Some(&self.owner), None)
                .await;
            assert_eq!(s, 200, "{run}");
            if run["state"] != "running" {
                return run;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("the import did not finish");
    }

    async fn issues(&self) -> Vec<Row> {
        let mut read = self.srv.state.store.begin(self.ws).await.unwrap();
        let rows = read.all().await.unwrap();
        rows.into_iter()
            .filter(|r| r.model == ModelKind::Issue)
            .collect()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_project_imported_twice_comes_in_once(pool: PgPool) {
    let site = fake_jira().await;
    let rig = rig(pool, true).await;
    let body = json!({
        "project": "eng", "site": format!("{site}/some/page"),
        "email": "ada@example.test", "token": TOKEN,
    });
    for round in 0..2 {
        let (s, j) = rig.start(body.clone()).await;
        assert_eq!(s, 202, "{j}");
        let run = rig.finished(&text(&j["id"])).await;
        assert_eq!(run["state"], "done", "{run}");
        assert_eq!(run["issues"], 3);
        assert_eq!(rig.issues().await.len(), 3, "round {round}");
        assert!(!run.to_string().contains(TOKEN));
    }
    let issues = rig.issues().await;
    let child = issues
        .iter()
        .find(|r| r.str("title") == "Issue ENG-2")
        .unwrap();
    let parent = issues
        .iter()
        .find(|r| r.str("title") == "Issue ENG-1")
        .unwrap();
    assert_eq!(child.id_field("parent_id"), Some(parent.id));
    // The token is nowhere in the database.
    let kept: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM import_runs WHERE array_to_string(report, ' ') LIKE '%' || $1 || '%'",
    )
    .bind(TOKEN)
    .fetch_one(&rig.srv.state.pg)
    .await
    .unwrap();
    assert_eq!(kept, 0);
    let (_, list) = rig
        .srv
        .call(
            Method::GET,
            &format!("/workspaces/{}/imports", rig.ws),
            Some(&rig.owner),
            None,
        )
        .await;
    assert_eq!(list["runs"].as_array().unwrap().len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_export_file_imports_the_same_way(pool: PgPool) {
    let rig = rig(pool, false).await;
    let csv = "Summary,Issue key,Issue id,Status,Status Category,Priority,Assignee,Created\n\
               First,ENG-1,10001,To Do,To Do,High,Ada,02/Dec/26 10:00 AM\n\
               Second,ENG-2,10002,Done,Done,Low,,03/Dec/26 9:00 AM\n";
    for _ in 0..2 {
        let (s, j) = rig.start(json!({ "project": "ENG", "csv": csv })).await;
        assert_eq!(s, 202, "{j}");
        let run = rig.finished(&text(&j["id"])).await;
        assert_eq!(run["state"], "done", "{run}");
    }
    assert_eq!(rig.issues().await.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn private_addresses_and_strangers_are_refused(pool: PgPool) {
    let site = fake_jira().await;
    let rig = rig(pool, false).await;
    for site in [
        site.as_str(),
        "https://127.0.0.1/",
        "https://169.254.169.254/",
    ] {
        let body = json!({ "project": "ENG", "site": site, "token": TOKEN });
        let (s, j) = rig.start(body).await;
        assert_eq!(s, 400, "{site} {j}");
    }
    // Neither both ways in nor none.
    let (s, _) = rig.start(json!({ "project": "ENG" })).await;
    assert_eq!(s, 400);
    let (s, _) = rig.start(json!({ "project": "E N G", "csv": "x" })).await;
    assert_eq!(s, 400);
    // Someone who is not an admin of the workspace, and nobody at all.
    let eve = rig.srv.sign_in(&rig.mail, "eve@example.test").await;
    let path = format!("/workspaces/{}/imports/jira", rig.ws);
    let body = json!({ "project": "ENG", "csv": "x" });
    let (s, _) = rig
        .srv
        .call(Method::POST, &path, Some(&eve), Some(body.clone()))
        .await;
    assert_eq!(s, 403);
    let path = format!("/workspaces/{}/imports/jira", rig.ws);
    let (s, _) = rig
        .srv
        .call(
            Method::POST,
            &path,
            None,
            Some(json!({ "project": "ENG", "csv": "x" })),
        )
        .await;
    assert_eq!(s, 401);
}
