//! The `/mcp` endpoints end to end (real axum + Postgres): who gets in, what the read-only one
//! refuses, and the agent tools beyond filing issues.
use bus::{Bus, MemoryBus};
use serde_json::{Value as J, json};
use server::{config::Config, router, state_from_pool};
use sqlx::PgPool;
use std::sync::Arc;

struct Srv {
    base: String,
    http: reqwest::Client,
    token: String,
}

async fn serve(pool: PgPool) -> Srv {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    cfg.rate_limit_per_sec = 10_000.0;
    let bus: Arc<dyn Bus> = Arc::new(MemoryBus::default());
    let app = router(state_from_pool(cfg, pool, bus, None).unwrap());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let mut srv = Srv {
        base: format!("http://{addr}"),
        http: reqwest::Client::new(),
        token: String::new(),
    };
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
            json!({"name": "HQ", "slug": "hq-mcp", "team_key": "TRK", "team_name": "Tracklet"}),
        )
        .await;
    let agent = srv
        .post(
            &format!("/workspaces/{}/agents", ws["id"].as_str().unwrap()),
            &owner,
            json!({"name": "Claude", "team_ids": [ws["team_id"]]}),
        )
        .await;
    srv.token = agent["token"].as_str().unwrap().to_string();
    srv
}

impl Srv {
    async fn post(&self, path: &str, tok: &str, body: J) -> J {
        let resp = self
            .http
            .post(format!("{}{path}", self.base))
            .bearer_auth(tok)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = resp.status();
        let j: J = resp.json().await.unwrap_or(J::Null);
        assert!(status.is_success(), "{path}: {status} {j}");
        j
    }

    fn request(&self, path: &str, method: &str, params: J) -> reqwest::RequestBuilder {
        self.http
            .post(format!("{}{path}", self.base))
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-06-18")
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
    }

    async fn rpc(&self, path: &str, method: &str, params: J) -> J {
        let resp = self
            .request(path, method, params)
            .bearer_auth(&self.token)
            .send()
            .await
            .unwrap();
        let status = resp.status();
        let text = resp.text().await.unwrap();
        assert!(status.is_success(), "{method}: {status} {text}");
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{method}: {e}: {text}"))
    }

    /// The text of a tool's result, as JSON.
    async fn tool(&self, name: &str, arguments: J) -> J {
        let r = self
            .rpc(
                "/mcp",
                "tools/call",
                json!({"name": name, "arguments": arguments}),
            )
            .await;
        assert!(r.get("error").is_none(), "{name}: {r}");
        let text = r["result"]["content"][0]["text"].as_str().unwrap_or("");
        serde_json::from_str(text).unwrap_or_else(|_| json!(text))
    }

    async fn refused(&self, path: &str, name: &str, arguments: J) -> String {
        let r = self
            .rpc(
                path,
                "tools/call",
                json!({"name": name, "arguments": arguments}),
            )
            .await;
        r["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("{name} was accepted: {r}"))
            .to_string()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_a_token_gets_in_and_a_browser_page_never(pool: PgPool) {
    let srv = serve(pool).await;
    let anonymous = srv
        .request("/mcp", "tools/list", json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401);
    // A Bearer challenge that says where to sign in (RFC 9728).
    let challenge = anonymous.headers()["www-authenticate"].to_str().unwrap();
    assert!(
        challenge.starts_with("Bearer resource_metadata=\""),
        "{challenge}"
    );
    let wrong = srv
        .request("/mcp/readonly", "tools/list", json!({}))
        .bearer_auth("nonsense")
        .send()
        .await
        .unwrap();
    assert_eq!(wrong.status(), 401);
    let page = srv
        .request("/mcp", "tools/list", json!({}))
        .bearer_auth(&srv.token)
        .header("origin", "https://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), 403);
    let opened = srv
        .rpc(
            "/mcp",
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        )
        .await;
    assert!(
        opened["result"]["capabilities"]["tools"].is_object(),
        "{opened}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_read_only_endpoint_reads_and_changes_nothing(pool: PgPool) {
    let srv = serve(pool).await;
    let listed = srv.rpc("/mcp/readonly", "tools/list", json!({})).await;
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(names.contains(&"get_issue") && !names.contains(&"create_issue"));
    let teams = srv
        .rpc(
            "/mcp/readonly",
            "tools/call",
            json!({"name": "list_teams", "arguments": {}}),
        )
        .await;
    let text = teams["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("TRK"), "{text}");
    let why = srv
        .refused(
            "/mcp/readonly",
            "create_issue",
            json!({"team": "TRK", "title": "no"}),
        )
        .await;
    assert!(why.contains("not available"), "{why}");
    assert_eq!(
        srv.tool("search_issues", json!({})).await["total"],
        json!(0)
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_agent_relates_closes_deletes_and_plans(pool: PgPool) {
    let srv = serve(pool).await;
    for title in ["Original", "Copy"] {
        srv.tool("create_issue", json!({"team": "TRK", "title": title}))
            .await;
    }
    srv.tool(
        "comment",
        json!({"issue": "TRK-1", "body": "The handshake stalls"}),
    )
    .await;
    let found = srv
        .tool("search_issues", json!({"query": "handshake"}))
        .await;
    assert_eq!(found["issues"][0]["identifier"], "TRK-1", "{found}");

    let copy = srv
        .tool(
            "relate_issues",
            json!({"issue": "TRK-2", "kind": "duplicate_of", "other": "TRK-1"}),
        )
        .await;
    assert_eq!(copy["state"]["name"], "Canceled", "{copy}");
    assert_eq!(copy["relations"][0]["kind"], "duplicate_of");
    let original = srv.tool("get_issue", json!({"issue": "TRK-1"})).await;
    assert_eq!(original["relations"][0]["kind"], "duplicated_by");
    let apart = srv
        .tool(
            "unrelate_issues",
            json!({"issue": "TRK-1", "other": "TRK-2"}),
        )
        .await;
    assert_eq!(apart["relations"], json!([]));

    let gone = srv.tool("delete_issue", json!({"issue": "TRK-2"})).await;
    assert_eq!(
        (&gone["deleted"], &gone["archived"]),
        (&json!(true), &json!(true))
    );
    let back = srv
        .tool("delete_issue", json!({"issue": "TRK-2", "restore": true}))
        .await;
    assert_eq!(
        (&back["deleted"], &back["archived"]),
        (&json!(false), &json!(false))
    );
    let put = srv.tool("archive_issue", json!({"issue": "TRK-2"})).await;
    assert_eq!(put["archived"], json!(true));

    let cycle = srv
        .tool(
            "create_cycle",
            json!({"team": "TRK", "starts": "2030-01-07", "ends": "2030-01-20"}),
        )
        .await;
    assert_eq!(cycle["starts"], "2030-01-07", "{cycle}");
    let number = cycle["number"].to_string();
    let planned = srv
        .tool("update_issue", json!({"issue": "TRK-1", "cycle": number}))
        .await;
    assert_eq!(planned["cycle_id"], cycle["id"]);
    let cycles = srv.tool("list_cycles", json!({"team": "TRK"})).await;
    assert_eq!(cycles["cycles"][0]["issues"], json!(1));

    srv.tool("create_project", json!({"name": "Web app", "team": "TRK"}))
        .await;
    let project = srv
        .tool(
            "update_project",
            json!({"project": "Web app", "status": "in_progress", "target_date": "2030-03-01"}),
        )
        .await;
    assert_eq!(project["status"], "in_progress", "{project}");
    srv.tool(
        "post_project_update",
        json!({"project": "Web app", "health": "at_risk", "body": "Slow build"}),
    )
    .await;
    let updates = srv
        .tool("list_project_updates", json!({"project": "Web app"}))
        .await;
    assert_eq!(updates["updates"][0]["health"], "at_risk");
    assert_eq!(updates["updates"][0]["author"], "Claude");
}
