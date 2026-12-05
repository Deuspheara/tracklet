//! The public API's planning rows end to end (real axum + Postgres): an agent creates a project,
//! milestone and label, files an issue into them and reads the names back.
use bus::{Bus, MemoryBus};
use serde_json::{Value as J, json};
use server::{config::Config, router, state_from_pool};
use sqlx::PgPool;
use std::sync::Arc;

struct Srv {
    base: String,
    http: reqwest::Client,
}

async fn serve(pool: PgPool) -> Srv {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    let bus: Arc<dyn Bus> = Arc::new(MemoryBus::default());
    let app = router(state_from_pool(cfg, pool, bus, None).unwrap());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Srv {
        base: format!("http://{addr}"),
        http: reqwest::Client::new(),
    }
}

impl Srv {
    async fn send(&self, method: reqwest::Method, path: &str, tok: &str, body: Option<J>) -> J {
        let mut r = self
            .http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(tok);
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        let status = resp.status();
        let j: J = resp.json().await.unwrap_or(J::Null);
        assert!(status.is_success(), "{path}: {status} {j}");
        j
    }
    async fn post(&self, path: &str, tok: &str, body: J) -> J {
        self.send(reqwest::Method::POST, path, tok, Some(body))
            .await
    }
    async fn get(&self, path: &str, tok: &str) -> J {
        self.send(reqwest::Method::GET, path, tok, None).await
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn agent_plans_a_project_and_files_issues_into_it(pool: PgPool) {
    let srv = serve(pool).await;
    let login = srv
        .post(
            "/auth/dev-login",
            "",
            json!({"email": "owner@example.test"}),
        )
        .await;
    let owner = login["session_token"].as_str().unwrap().to_string();
    let ws = srv
        .post(
            "/workspaces",
            &owner,
            json!({"name": "HQ", "slug": "hq-test", "team_key": "TRK", "team_name": "Tracklet"}),
        )
        .await;
    let agent = srv
        .post(
            &format!("/workspaces/{}/agents", ws["id"].as_str().unwrap()),
            &owner,
            json!({"name": "Claude", "team_ids": [ws["team_id"]]}),
        )
        .await;
    let tok = agent["token"].as_str().unwrap();

    let project = srv
        .post(
            "/api/v1/projects",
            tok,
            json!({"name": "Desktop app", "status": "in_progress", "team": "TRK"}),
        )
        .await;
    assert_eq!(project["status"], "in_progress");
    srv.post(
        "/api/v1/milestones",
        tok,
        json!({"project": "Desktop app", "name": "Daily driver"}),
    )
    .await;
    srv.post("/api/v1/labels/new", tok, json!({"name": "Polish"}))
        .await;
    let issue = srv
        .post(
            "/api/v1/issues",
            tok,
            json!({"team": "TRK", "title": "Smooth board", "project": "desktop app",
                   "milestone": "Daily driver", "labels": ["polish"],
                   "delegate_agent_id": agent["agent_id"]}),
        )
        .await;
    assert_eq!(issue["project"], "Desktop app");
    assert_eq!(issue["milestone"], "Daily driver");
    assert_eq!(issue["labels"], json!(["Polish"]));

    srv.post(
        "/api/v1/issues/TRK-1/comments",
        tok,
        json!({"body": "On it."}),
    )
    .await;
    let got = srv.get("/api/v1/issues/TRK-1", tok).await;
    assert_eq!(got["comments"][0]["author"], "Claude");
    let mine = srv.get("/api/v1/me/delegated", tok).await;
    assert_eq!(mine["issues"][0]["identifier"], "TRK-1");

    let cleared = srv
        .send(
            reqwest::Method::PATCH,
            "/api/v1/issues/TRK-1",
            tok,
            Some(json!({"milestone": "none", "project": "none", "state": "Done"})),
        )
        .await;
    assert!(cleared["project"].is_null() && cleared["milestone"].is_null());
    let projects = srv.get("/api/v1/projects", tok).await;
    assert_eq!(projects["projects"][0]["issues"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn markdown_goes_in_as_rich_text_and_comes_back_as_markdown(pool: PgPool) {
    let srv = serve(pool.clone()).await;
    let login = srv
        .post(
            "/auth/dev-login",
            "",
            json!({"email": "owner@example.test"}),
        )
        .await;
    let owner = login["session_token"].as_str().unwrap().to_string();
    let ws = srv
        .post(
            "/workspaces",
            &owner,
            json!({"name": "HQ", "slug": "hq-md", "team_key": "TRK", "team_name": "Tracklet"}),
        )
        .await;
    let agent = srv
        .post(
            &format!("/workspaces/{}/agents", ws["id"].as_str().unwrap()),
            &owner,
            json!({"name": "Claude", "team_ids": [ws["team_id"]]}),
        )
        .await;
    let tok = agent["token"].as_str().unwrap();
    let written = "## Goal\nShip **it**.\n\n- [ ] test\n- [x] code";
    let issue = srv
        .post(
            "/api/v1/issues",
            tok,
            json!({"team": "TRK", "title": "Markdown", "description": written}),
        )
        .await;
    assert_eq!(issue["description"], written);
    srv.post(
        "/api/v1/issues/TRK-1/comments",
        tok,
        json!({"body": "Done in `abc123`."}),
    )
    .await;
    let got = srv.get("/api/v1/issues/TRK-1", tok).await;
    assert_eq!(got["comments"][0]["body"], "Done in `abc123`.");
    // Sent back as read, nothing changes; a real change replaces the text.
    let patch = |body: &str| json!({ "description": body });
    let same = srv
        .send(
            reqwest::Method::PATCH,
            "/api/v1/issues/TRK-1",
            tok,
            Some(patch(written)),
        )
        .await;
    assert_eq!(same["description"], written);
    let next = "# Plan\n1. one\n2. two";
    let changed = srv
        .send(
            reqwest::Method::PATCH,
            "/api/v1/issues/TRK-1",
            tok,
            Some(patch(next)),
        )
        .await;
    assert_eq!(changed["description"], next);
}

#[sqlx::test(migrations = "../../migrations")]
async fn agent_groups_projects_under_an_initiative(pool: PgPool) {
    let srv = serve(pool).await;
    let login = srv
        .post(
            "/auth/dev-login",
            "",
            json!({"email": "owner@example.test"}),
        )
        .await;
    let owner = login["session_token"].as_str().unwrap().to_string();
    let ws = srv
        .post(
            "/workspaces",
            &owner,
            json!({"name": "HQ", "slug": "hq-init", "team_key": "TRK", "team_name": "Tracklet"}),
        )
        .await;
    let agent = srv
        .post(
            &format!("/workspaces/{}/agents", ws["id"].as_str().unwrap()),
            &owner,
            json!({"name": "Claude", "team_ids": [ws["team_id"]]}),
        )
        .await;
    let tok = agent["token"].as_str().unwrap();
    for name in ["Sync", "Desktop"] {
        srv.post("/api/v1/projects", tok, json!({"name": name}))
            .await;
    }
    srv.post(
        "/api/v1/issues",
        tok,
        json!({"team": "TRK", "title": "Offline queue", "project": "Sync", "state": "Done"}),
    )
    .await;
    let made = srv
        .post(
            "/api/v1/initiatives",
            tok,
            json!({"name": "Offline", "status": "active", "projects": ["sync", "Sync"]}),
        )
        .await;
    assert_eq!(made["status"], "active");
    assert_eq!(made["projects"].as_array().unwrap().len(), 1);
    assert_eq!(
        (made["issues"].as_i64(), made["done"].as_i64()),
        (Some(1), Some(1))
    );
    // Adding a project twice changes nothing the second time.
    for _ in 0..2 {
        let i = srv
            .post(
                "/api/v1/initiatives/projects",
                tok,
                json!({"initiative": "offline", "project": "Desktop"}),
            )
            .await;
        assert_eq!(i["projects"].as_array().unwrap().len(), 2);
    }
    let list = srv.get("/api/v1/initiatives", tok).await;
    assert_eq!(list["initiatives"][0]["name"], "Offline");
    assert_eq!(list["initiatives"][0]["health"], J::Null);
    // A sub-initiative adds its projects' issues to the progress of the one above.
    srv.post(
        "/api/v1/issues",
        tok,
        json!({"team": "TRK", "title": "Tabs", "project": "Desktop"}),
    )
    .await;
    let top = srv
        .post("/api/v1/initiatives", tok, json!({"name": "Product"}))
        .await;
    assert_eq!(
        (top["priority"].as_str(), top["issues"].as_i64()),
        (Some("none"), Some(0))
    );
    let sub = srv
        .post(
            "/api/v1/initiatives",
            tok,
            json!({"name": "Speed", "parent": "product", "priority": "high",
                   "status": "proposed", "projects": ["Desktop"]}),
        )
        .await;
    assert_eq!(sub["parent_id"], top["id"]);
    assert_eq!(
        (sub["priority"].as_str(), sub["status"].as_str()),
        (Some("high"), Some("proposed"))
    );
    let list = srv.get("/api/v1/initiatives", tok).await;
    let product = list["initiatives"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "Product")
        .unwrap();
    assert_eq!(product["issues"], 1);
    assert!(product["projects"].as_array().unwrap().is_empty());
}
