//! The person responsible and the agent doing the work kept apart (TRK-204), end to end (real
//! axum + Postgres): issues found by their delegate, and only an agent can be one.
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
    async fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        tok: &str,
        body: Option<J>,
    ) -> (u16, J) {
        let mut r = self
            .http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(tok);
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        let status = resp.status().as_u16();
        (status, resp.json().await.unwrap_or(J::Null))
    }
    async fn ok(&self, method: reqwest::Method, path: &str, tok: &str, body: Option<J>) -> J {
        let (s, j) = self.send(method, path, tok, body).await;
        assert_eq!(s, 200, "{path}: {j}");
        j
    }
}

/// The identifiers a search by `delegate` finds, sorted.
async fn found(srv: &Srv, ws: &str, tok: &str, delegate: &str) -> (u16, Vec<String>) {
    let path = format!(
        "/api/v1/issues?workspace={ws}&delegate={}",
        urlencode(delegate)
    );
    let (s, j) = srv.send(reqwest::Method::GET, &path, tok, None).await;
    let mut ids: Vec<String> = j["issues"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|i| i["identifier"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    (s, ids)
}

fn urlencode(s: &str) -> String {
    s.replace(' ', "%20")
}

#[sqlx::test(migrations = "../../migrations")]
async fn issues_are_found_by_delegate_and_only_agents_are_delegates(pool: PgPool) {
    use reqwest::Method as M;
    let srv = serve(pool).await;
    let login = srv
        .ok(
            M::POST,
            "/auth/dev-login",
            "",
            Some(json!({"email": "ada@example.test"})),
        )
        .await;
    let owner = login["session_token"].as_str().unwrap().to_string();
    let ws = srv
        .ok(
            M::POST,
            "/workspaces",
            &owner,
            Some(json!({"name": "HQ", "slug": "hq", "team_key": "ENG", "team_name": "Eng"})),
        )
        .await;
    let mut bots = vec![];
    for name in ["HomeControl App", "AwMesh"] {
        let made = srv
            .ok(
                M::POST,
                &format!("/workspaces/{}/agents", ws["id"].as_str().unwrap()),
                &owner,
                Some(json!({"name": name, "team_ids": [ws["team_id"]]})),
            )
            .await;
        bots.push((
            made["token"].as_str().unwrap().to_string(),
            made["agent_id"].clone(),
        ));
    }
    let w = ws["id"].as_str().unwrap().to_string();
    let w = w.as_str();
    let (home, home_id) = (&bots[0].0, &bots[0].1);
    let (mesh, mesh_id) = (&bots[1].0, &bots[1].1);
    let ada = srv.ok(M::GET, "/api/v1/me", home, None).await;
    assert_eq!(ada["user"]["id"], *home_id);
    let person = srv.ok(M::GET, "/api/v1/me", &owner, None).await["user"]["id"].clone();

    // ENG-1 by HomeControl for itself, ENG-2 handed to AwMesh by the person, ENG-3 nobody's.
    let issue = async |tok: &str, title: &str, delegate: &J| {
        let mut body =
            json!({"workspace": w, "team": "ENG", "title": title, "assignee_id": person});
        if !delegate.is_null() {
            body["delegate_agent_id"] = delegate.clone();
        }
        srv.ok(M::POST, "/api/v1/issues", tok, Some(body)).await
    };
    issue(home, "Lights", home_id).await;
    issue(&owner, "Mesh", mesh_id).await;
    let third = issue(&owner, "Nobody's", &J::Null).await;
    assert_eq!(third["identifier"], "ENG-3");

    let one = |s: &str| vec![s.to_string()];
    assert_eq!(
        found(&srv, w, &owner, home_id.as_str().unwrap()).await,
        (200, one("ENG-1"))
    );
    assert_eq!(found(&srv, w, &owner, "awmesh").await, (200, one("ENG-2")));
    assert_eq!(found(&srv, w, home, "me").await, (200, one("ENG-1")));
    assert_eq!(found(&srv, w, mesh, "ME").await, (200, one("ENG-2")));
    assert_eq!(found(&srv, w, &owner, "none").await, (200, one("ENG-3")));
    // Not an agent: said so, rather than finding nothing.
    for wrong in ["Nobody", person.as_str().unwrap()] {
        let (s, ids) = found(&srv, w, &owner, wrong).await;
        assert_eq!((s, ids.len()), (400, 0), "{wrong}");
    }
    // The assignee stays the person's, whoever works on it.
    let got = srv
        .ok(
            M::GET,
            &format!("/api/v1/issues/ENG-1?workspace={w}"),
            &owner,
            None,
        )
        .await;
    assert_eq!(got["assignee_id"], person);
    assert_eq!(got["delegate"], "HomeControl App");

    // A person is never a delegate: refused when made and when changed.
    let (s, j) = srv
        .send(
            M::POST,
            "/api/v1/issues",
            home,
            Some(json!({"team": "ENG", "title": "Wrong", "delegate_agent_id": person})),
        )
        .await;
    assert!(!(200..300).contains(&s), "{s} {j}");
    assert!(j.to_string().contains("delegate must be an agent"), "{j}");
    let (s, j) = srv
        .send(
            M::PATCH,
            "/api/v1/issues/ENG-3",
            home,
            Some(json!({"delegate_agent_id": person})),
        )
        .await;
    assert!(!(200..300).contains(&s), "{s} {j}");
    let got = srv
        .ok(
            M::GET,
            &format!("/api/v1/issues/ENG-3?workspace={w}"),
            &owner,
            None,
        )
        .await;
    assert!(got["delegate_agent_id"].is_null(), "{got}");
    let (_, all) = found(&srv, w, &owner, "none").await;
    assert_eq!(all, one("ENG-3"), "no issue named Wrong was made");
}
