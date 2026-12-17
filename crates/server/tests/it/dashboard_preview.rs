//! A dashboard is looked at before it is saved: what its charts can be made of, and their figures,
//! which are the ones the saved board shows, over what the caller may read and no more.
use crate::support::*;
use model::*;
use protocol::ServerMsg;
use reqwest::Method;
use serde_json::{Value as J, json};
use sqlx::PgPool;
use sync_server::testkit::{tx, user_ctx};
use uuid::Uuid;

async fn sign_in(srv: &Srv, email: &str) -> (String, Uuid) {
    let body = json!({ "email": email });
    let (s, j) = srv
        .call(Method::POST, "/auth/dev-login", None, Some(body))
        .await;
    assert_eq!(s, 200, "{j}");
    let account = text(&j["account_id"]).parse().unwrap();
    (text(&j["session_token"]), account)
}

async fn post(srv: &Srv, path: &str, token: &str, body: J) -> J {
    let (s, j) = srv.call(Method::POST, path, Some(token), Some(body)).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

async fn get(srv: &Srv, path: &str, token: &str) -> J {
    let (s, j) = srv.call(Method::GET, path, Some(token), None).await;
    assert_eq!(s, 200, "{path}: {j}");
    j
}

/// What the owner's browser app reads at `path`.
async fn browser(srv: &Srv, path: &str, session: &str) -> J {
    let response = srv
        .http
        .get(format!("{}{path}", srv.base))
        .header("cookie", format!("tl_session={session}"))
        .header("x-tracklet-web", "1")
        .send()
        .await
        .unwrap();
    let status = response.status();
    let j: J = response.json().await.unwrap_or(J::Null);
    assert!(status.is_success(), "{path}: {status} {j}");
    j
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_preview_shows_the_boards_figures_and_saves_nothing(pool: PgPool) {
    let srv = replica(pool, |c| {
        c.dev_auth = true;
        c.rate_limit_per_sec = 10_000.0;
    })
    .await;
    let (owner, owner_id) = sign_in(&srv, "alice@example.com").await;
    let body =
        json!({"name": "Acme", "slug": "acme", "team_name": "Engineering", "team_key": "ENG"});
    let made = post(&srv, "/workspaces", &owner, body).await;
    let (ws, team) = (text(&made["id"]), text(&made["team_id"]));

    // A team the second person is not in.
    let hidden = Uuid::now_v7();
    let ops = sync_server::default_team_ops(hidden, "Hidden", "HID", 0, &[owner_id]);
    let made = srv
        .state
        .engine
        .mutate(&user_ctx(ws.parse().unwrap(), owner_id), tx(ops))
        .await
        .unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");

    let invite = json!({"email": "ada@example.com", "role": ROLE_MEMBER, "team_id": team});
    let inv = post(
        &srv,
        &format!("/workspaces/{ws}/invitations"),
        &owner,
        invite,
    )
    .await;
    let (ada_session, _) = sign_in(&srv, "ada@example.com").await;
    let accept = json!({"token": inv["token"]});
    post(&srv, "/invitations/accept", &ada_session, accept).await;

    let key = |session: String, scopes: &'static str| {
        let (srv, ws) = (&srv, &ws);
        async move {
            let body = json!({"name": "k", "scopes": scopes});
            let made = post(srv, &format!("/workspaces/{ws}/tokens"), &session, body).await;
            text(&made["token"])
        }
    };
    let writer = key(owner.clone(), "read write").await;
    let reader = key(owner.clone(), "read").await;
    let ada = key(ada_session, "read").await;

    let at = |path: &str| format!("/api/v1/{path}?workspace={ws}");
    for (team, title, priority) in [
        ("ENG", "Broken login", 1),
        ("ENG", "Slow board", 3),
        ("ENG", "New sidebar", 1),
        ("HID", "Secret one", 1),
        ("HID", "Secret two", 2),
    ] {
        let body = json!({"workspace": ws, "team": team, "title": title, "priority": priority});
        post(&srv, "/api/v1/issues", &writer, body).await;
    }
    let body = json!({"workspace": ws, "name": "Urgent", "conditions": [
        {"field": "priority", "values": ["urgent"]}]});
    let view = post(&srv, "/api/v1/views", &writer, body).await;

    let options = get(&srv, &at("dashboard-options"), &ada).await;
    assert_eq!(options["kinds"], json!(["columns", "trend", "number"]));
    assert_eq!(options["teams"][0]["key"], "ENG", "{options}");
    assert_eq!(options["teams"].as_array().unwrap().len(), 1, "{options}");
    assert_eq!(
        options["views"],
        json!([{"id": view["id"], "name": "Urgent"}])
    );
    let all = get(&srv, &at("dashboard-options"), &reader).await;
    assert_eq!(all["teams"][1]["key"], "HID", "{all}");

    // An agent reads the same choices through its tool.
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                      "params": {"name": "dashboard_options", "arguments": {}}});
    let answer: J = srv
        .http
        .post(format!("{}/mcp?workspace={ws}", srv.base))
        .bearer_auth(&reader)
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18")
        .json(&call)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let said = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert_eq!(serde_json::from_str::<J>(said).unwrap(), all, "{answer}");

    let tiles = json!([
        {"slice": "status", "segment": "priority"},
        {"kind": "number", "view": "Urgent"},
        {"kind": "trend", "team": "ENG"},
        {"slice": "priority", "segment": "priority", "measure": "cycle_time"},
    ]);
    let body = json!({"workspace": ws, "tiles": tiles});
    // Reading is enough: nothing is written.
    let seen = post(&srv, "/api/v1/dashboard-preview", &reader, body.clone()).await;
    let view_id = text(&view["id"]);
    let filter = browser(
        &srv,
        &format!("/api/web/workspaces/{ws}/records/view"),
        &owner,
    )
    .await["rows"][0]["filter"]
        .as_str()
        .unwrap()
        .to_string();
    let filter: String = url::form_urlencoded::byte_serialize(filter.as_bytes()).collect();
    // The queries the browser app makes for those four charts.
    let asked = [
        "measure=count&by=Status&segment=Priority".to_string(),
        format!("measure=count&by=Status&filter={filter}"),
        format!("measure=count&by=Status&team={team}"),
        "measure=cycle_time&by=Priority".to_string(),
    ];
    for (i, query) in asked.iter().enumerate() {
        let path = format!("/api/web/workspaces/{ws}/insights?{query}");
        let board = browser(&srv, &path, &owner).await;
        assert_eq!(seen["tiles"][i]["figures"], board, "chart {i}: {query}");
    }
    assert_eq!(seen["tiles"][0]["figures"]["issues"], 5);
    assert_eq!(seen["tiles"][1]["figures"]["issues"], 3);
    assert_eq!(seen["tiles"][1]["tile"]["scope"], json!({"view": view_id}));

    let hers = post(&srv, "/api/v1/dashboard-preview", &ada, body).await;
    assert_eq!(hers["tiles"][0]["figures"]["issues"], 3, "{hers}");
    assert_eq!(hers["tiles"][1]["figures"]["issues"], 2, "{hers}");
    let body = json!({"workspace": ws, "tiles": [{"team": "HID"}]});
    let (s, j) = srv
        .call(
            Method::POST,
            "/api/v1/dashboard-preview",
            Some(&ada),
            Some(body),
        )
        .await;
    assert!(
        s == 404 || j["tiles"][0]["figures"]["issues"] == 0,
        "{s} {j}"
    );

    for (tiles, said) in [
        (json!([]), "1 to 8"),
        (json!(vec![json!({}); 9]), "1 to 8"),
        (json!([{"slice": "mood"}]), "slice must be one of"),
    ] {
        let body = json!({"workspace": ws, "tiles": tiles});
        let (s, j) = srv
            .call(
                Method::POST,
                "/api/v1/dashboard-preview",
                Some(&reader),
                Some(body),
            )
            .await;
        assert_eq!(s, 400, "{j}");
        assert!(j.to_string().contains(said), "{j}");
    }
    // The reader's date and no other.
    let body = json!({"workspace": ws, "today": 1_000_000});
    let (s, j) = srv
        .call(
            Method::POST,
            "/api/v1/dashboard-preview",
            Some(&reader),
            Some(body),
        )
        .await;
    assert_eq!(s, 400, "{j}");
    // Without charts, those a new dashboard starts with; and still no dashboard.
    let body = json!({"workspace": ws});
    let plain = post(&srv, "/api/v1/dashboard-preview", &reader, body).await;
    assert_eq!(plain["tiles"].as_array().unwrap().len(), 4);
    let saved = get(&srv, &at("dashboards"), &reader).await;
    assert_eq!(saved["dashboards"], json!([]));
}
