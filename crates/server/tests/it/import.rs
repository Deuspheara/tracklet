//! Importing from Linear and GitHub end to end, against stand-ins for their APIs: what is
//! read across pages, what arrives in the workspace, and that a second run adds nothing.
use crate::support;

use axum::extract::Query;
use axum::routing::{get, post};
use axum::{Json, Router};
use model::*;
use reqwest::Method;
use serde_json::{Value as J, json};
use server::import::{self, Bundle};
use sqlx::PgPool;
use std::collections::HashMap;
use support::*;
use sync_server::Store;
use uuid::Uuid;

async fn stand_in(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    base
}

fn page(nodes: J, next: Option<&str>) -> J {
    json!({"pageInfo": {"hasNextPage": next.is_some(), "endCursor": next}, "nodes": nodes})
}

fn linear_issue(n: i64, extra: J) -> J {
    let mut issue = json!({
        "id": format!("i{n}"), "identifier": format!("LIN-{n}"), "number": n,
        "title": format!("Issue {n}"), "description": "Some **bold** text",
        "url": format!("https://linear.app/acme/issue/LIN-{n}"), "priority": 2,
        "estimate": 3, "dueDate": "2027-03-01", "createdAt": "2026-01-02T03:04:05.000Z",
        "archivedAt": null, "team": {"key": "LIN"}, "state": {"id": "s-doing"},
        "assignee": {"id": "u-ana"}, "creator": {"id": "u-bo"},
        "labels": {"nodes": [{"id": "l-bug"}]}, "project": {"id": "p1"}, "parent": null,
        "comments": page(json!([]), None),
    });
    for (k, v) in extra.as_object().unwrap() {
        issue[k] = v.clone();
    }
    issue
}

async fn linear(Json(body): Json<J>) -> Json<J> {
    let query = body["query"].as_str().unwrap_or_default();
    let after = body["variables"]["after"].as_str();
    let said = |id: &str, text: &str, at: &str, parent: J| json!({"id": id, "body": text, "createdAt": at, "user": {"id": "u-ana"}, "parent": parent});
    let data = if query.contains("issue(id: $id)") {
        let more = json!([said(
            "c2",
            "A reply",
            "2026-01-04T00:00:00Z",
            json!({"id": "c1"})
        )]);
        json!({"issue": {"page": page(more, None)}})
    } else if query.contains("teams(") {
        json!({"page": page(json!([{"key": "LIN", "name": "Linear team", "states": {"nodes": [
            {"id": "s-doing", "name": "Doing", "type": "started", "color": "#f2c94c", "position": 2.0},
            {"id": "s-todo", "name": "Todo", "type": "unstarted", "color": "#e2e2e2", "position": 1.0},
        ]}}]), None)})
    } else if query.contains("users(") {
        json!({"page": page(json!([
            {"id": "u-ana", "name": "Ana", "email": "OWNER@example.test"},
            {"id": "u-bo", "name": "Bo", "email": "bo@example.test"},
        ]), None)})
    } else if query.contains("issueLabels(") {
        json!({"page": page(json!([{"id": "l-bug", "name": "Bug", "color": "#eb5757", "team": null}]), None)})
    } else if query.contains("projects(") {
        json!({"page": page(json!([{"id": "p1", "name": "Launch", "description": "Ship", "state": "started",
            "color": "#5f64d5", "startDate": "2027-01-01", "targetDate": null, "lead": {"id": "u-ana"}}]), None)})
    } else if after.is_none() {
        let first = linear_issue(
            1,
            json!({"comments": page(
            json!([said("c1", "First comment", "2026-01-03T00:00:00Z", J::Null)]), Some("more"))}),
        );
        json!({"page": page(json!([first]), Some("two"))})
    } else {
        let child = linear_issue(
            2,
            json!({"parent": {"id": "i1"}, "assignee": null,
            "archivedAt": "2026-02-01T00:00:00Z"}),
        );
        json!({"page": page(json!([child]), None)})
    };
    Json(json!({"data": data}))
}

async fn workspace(srv: &Srv, mail: &Mailbox) -> (Uuid, Uuid) {
    let token = srv.sign_in(mail, "owner@example.test").await;
    let (status, ws) = srv
        .call(
            Method::POST,
            "/workspaces",
            Some(&token),
            Some(json!({"name": "Acme", "slug": "acme", "team_key": "ACM", "team_name": "Acme"})),
        )
        .await;
    assert_eq!(status, 200, "{ws}");
    let ws: Uuid = text(&ws["id"]).parse().unwrap();
    let rows = srv
        .state
        .store
        .begin(ws)
        .await
        .unwrap()
        .all()
        .await
        .unwrap();
    let owner = rows.iter().find(|r| r.model == ModelKind::User).unwrap().id;
    (ws, owner)
}

async fn all(srv: &Srv, ws: Uuid) -> Vec<Row> {
    srv.state
        .store
        .begin(ws)
        .await
        .unwrap()
        .all()
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_linear_workspace_arrives_once(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let (ws, owner) = workspace(&srv, &mail).await;
    let api = stand_in(Router::new().route("/graphql", post(linear))).await;
    let bundle = import::linear::fetch(&format!("{api}/graphql"), "lin_key")
        .await
        .unwrap();
    assert_eq!(bundle.issues.len(), 2, "both pages");
    assert_eq!(
        bundle.issues[0].comments.len(),
        2,
        "the rest of the comments"
    );
    // It survives being saved and read again.
    let bundle: Bundle = serde_json::from_slice(&serde_json::to_vec(&bundle).unwrap()).unwrap();
    let before = all(&srv, ws).await.len();
    let dry = import::apply(&srv.state, ws, owner, &bundle, false)
        .await
        .unwrap();
    assert!(dry.iter().any(|l| l.contains("2 issues to add")), "{dry:?}");
    assert_eq!(
        all(&srv, ws).await.len(),
        before,
        "a dry run writes nothing"
    );

    let done = import::apply(&srv.state, ws, owner, &bundle, true)
        .await
        .unwrap();
    assert_eq!(
        done.last().map(String::as_str),
        Some("Imported."),
        "{done:?}"
    );
    let rows = all(&srv, ws).await;
    let one = |model, field: &str, value: &str| {
        rows.iter()
            .find(|r| r.model == model && r.str(field) == value)
            .unwrap_or_else(|| panic!("no {model:?} {value}"))
    };
    let first = one(ModelKind::Issue, "title", "Issue 1");
    let child = one(ModelKind::Issue, "title", "Issue 2");
    assert_eq!(child.id_field("parent_id"), Some(first.id));
    assert!(first.int("number") < child.int("number"));
    assert!(child.get("archived_at").is_some_and(|v| !v.is_null()));
    assert_eq!(first.int("priority"), 2);
    // The member with that address is reused; the other joins without an account.
    assert_eq!(first.id_field("assignee_id"), Some(owner));
    let bo = one(ModelKind::User, "name", "Bo");
    assert_eq!(first.id_field("creator_id"), Some(bo.id));
    assert!(bo.str("email").ends_with("@import.invalid"));
    assert_eq!(
        first.id_field("state_id"),
        Some(one(ModelKind::WorkflowState, "name", "Doing").id)
    );
    assert_eq!(
        first.id_field("project_id"),
        Some(one(ModelKind::Project, "name", "Launch").id)
    );
    assert_eq!(
        first.ids("label_ids"),
        [one(ModelKind::Label, "name", "Bug").id]
    );
    let comments: Vec<&Row> = rows
        .iter()
        .filter(|r| r.model == ModelKind::Comment)
        .collect();
    assert_eq!(comments.len(), 2);
    assert!(
        comments
            .iter()
            .all(|c| c.id_field("author_id") == Some(owner))
    );
    assert_eq!(
        comments
            .iter()
            .filter(|c| c.id_field("parent_id").is_some())
            .count(),
        1
    );
    assert!(
        !rows.iter().any(|r| r.model == ModelKind::Notification),
        "an import notifies nobody"
    );

    let again = import::apply(&srv.state, ws, owner, &bundle, true)
        .await
        .unwrap();
    assert!(!again.iter().any(|l| l.contains("to add")), "{again:?}");
    assert_eq!(all(&srv, ws).await.len(), rows.len());
}

async fn listing(Query(q): Query<HashMap<String, String>>, which: &str) -> Json<J> {
    if q.get("page").map(String::as_str) != Some("1") {
        return Json(json!([]));
    }
    let ann = json!({"login": "ann", "id": 7});
    Json(match which {
        "labels" => json!([{"name": "ui", "color": "00ff00"}]),
        "milestones" => {
            json!([{"number": 1, "title": "v1", "state": "open", "due_on": "2027-05-01T00:00:00Z"}])
        }
        "comments" => {
            json!([{"id": 90, "user": ann, "body": "Seen", "created_at": "2026-01-02T00:00:00Z",
            "issue_url": "https://api.github.com/repos/a/b/issues/3"}])
        }
        _ => json!([
            {"number": 3, "title": "Broken", "body": null, "state": "closed", "state_reason": "not_planned",
             "user": ann, "assignee": null, "labels": [{"name": "ui"}], "milestone": {"number": 1},
             "html_url": "https://github.com/a/b/issues/3", "created_at": "2026-01-01T00:00:00Z"},
            {"number": 4, "title": "A pull request", "pull_request": {}, "user": ann},
        ]),
    })
}

#[sqlx::test(migrations = "../../migrations")]
async fn github_issues_join_an_existing_team(pool: PgPool) {
    let (srv, mail) = server(pool, |_| {}).await;
    let (ws, owner) = workspace(&srv, &mail).await;
    let app = Router::new()
        .route("/repos/a/b/labels", get(|q| listing(q, "labels")))
        .route("/repos/a/b/milestones", get(|q| listing(q, "milestones")))
        .route(
            "/repos/a/b/issues/comments",
            get(|q| listing(q, "comments")),
        )
        .route("/repos/a/b/issues", get(|q| listing(q, "issues")));
    let api = stand_in(app).await;
    let bundle = import::github::fetch(&api, None, "a/b", "acm")
        .await
        .unwrap();
    assert_eq!(bundle.issues.len(), 1, "pull requests are left out");
    let done = import::apply(&srv.state, ws, owner, &bundle, true)
        .await
        .unwrap();
    assert_eq!(
        done.last().map(String::as_str),
        Some("Imported."),
        "{done:?}"
    );
    let rows = all(&srv, ws).await;
    let teams = rows.iter().filter(|r| r.model == ModelKind::Team).count();
    assert_eq!(teams, 1, "the key names the team already there");
    let statuses: Vec<&str> = rows
        .iter()
        .filter(|r| r.model == ModelKind::WorkflowState)
        .map(|r| r.str("name"))
        .collect();
    assert_eq!(statuses.iter().filter(|s| **s == "Done").count(), 1);
    let issue = rows
        .iter()
        .find(|r| r.model == ModelKind::Issue)
        .expect("the issue");
    let status = rows
        .iter()
        .find(|r| Some(r.id) == issue.id_field("state_id"));
    assert_eq!(status.map(|s| s.int("kind")), Some(STATE_CANCELED));
    assert_eq!(issue.ids("label_ids").len(), 1);
    let ann = rows
        .iter()
        .find(|r| r.model == ModelKind::User && r.str("name") == "ann")
        .expect("ann");
    assert_eq!(issue.id_field("creator_id"), Some(ann.id));

    // What a forge wrote is remembered as such, also for rows an earlier import brought in.
    let written: Vec<Uuid> = rows
        .iter()
        .filter(|r| [ModelKind::Issue, ModelKind::Comment].contains(&r.model))
        .map(|r| r.id)
        .collect();
    assert_eq!(written.len(), 2);
    let marked = async || -> Vec<Uuid> {
        sqlx::query_scalar("SELECT row_id FROM outside_rows WHERE workspace_id = $1")
            .bind(ws)
            .fetch_all(&srv.state.pg)
            .await
            .unwrap()
    };
    let first = marked().await;
    assert!(written.iter().all(|id| first.contains(id)), "{first:?}");
    sqlx::query("DELETE FROM outside_rows")
        .execute(&srv.state.pg)
        .await
        .unwrap();
    import::apply(&srv.state, ws, owner, &bundle, true)
        .await
        .unwrap();
    let again = marked().await;
    assert!(written.iter().all(|id| again.contains(id)), "{again:?}");
}
