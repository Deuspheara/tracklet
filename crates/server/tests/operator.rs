//! Operator commands: a workspace's contents move into another one once, with numbers, comments
//! and history, and an agent gets tokens that work.
use bus::{Bus, MemoryBus};
use serde_json::{Value, json};
use server::{config::Config, operator, router, state_from_pool};
use sqlx::PgPool;
use std::sync::Arc;

#[sqlx::test(migrations = "../../migrations")]
async fn a_workspace_moves_into_another_once_and_the_agent_works(pool: PgPool) {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    let bus: Arc<dyn Bus> = Arc::new(MemoryBus::default());
    let st = state_from_pool(cfg, pool.clone(), bus, None).unwrap();
    let app = router(st.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        let svc = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum::serve(l, svc).await.unwrap()
    });
    let http = reqwest::Client::new();
    let post = async |path: &str, token: &str, body: Value| -> Value {
        let r = http
            .post(format!("{base}{path}"))
            .bearer_auth(token)
            .json(&body);
        let r = r.send().await.unwrap();
        assert!(r.status().is_success(), "{path}: {}", r.status());
        r.json().await.unwrap()
    };
    let get = async |path: &str, token: &str| -> Value {
        let r = http.get(format!("{base}{path}")).bearer_auth(token);
        r.send().await.unwrap().json().await.unwrap()
    };
    let mut sessions = vec![];
    for (email, slug, key) in [("a@x.test", "old", "TRK"), ("b@x.test", "new", "GEN")] {
        let login = post("/auth/dev-login", "", json!({ "email": email })).await;
        let session = login["session_token"].as_str().unwrap().to_string();
        let body = json!({"name": slug, "slug": slug, "team_key": key});
        post("/workspaces", &session, body).await;
        sessions.push(session);
    }
    let (_, agent) = operator::agent_token(&st, "old", "Claude").await.unwrap();
    let first = json!({"team": "TRK", "title": "Carried over"});
    let made = post("/api/v1/issues", &agent, first).await;
    assert_eq!(made["identifier"], "TRK-1");
    let note = json!({"body": "kept comment"});
    post("/api/v1/issues/TRK-1/comments", &agent, note).await;

    // A dry run changes nothing.
    let dry = operator::adopt(&st, &pool, Some("old"), "new", false);
    assert!(
        dry.await
            .unwrap()
            .iter()
            .any(|l| l.contains("issue to add"))
    );
    let (_, claude) = operator::agent_token(&st, "new", "Claude").await.unwrap();
    let seen = get("/api/v1/issues", &claude).await;
    assert_eq!(seen["issues"].as_array().unwrap().len(), 0);

    // The agent just made in the target is another account than the one coming along, so use a
    // fresh target for the real move.
    let body = json!({"name": "moved", "slug": "moved", "team_key": "GEN"});
    post("/workspaces", &sessions[1], body).await;
    let done = operator::adopt(&st, &pool, Some("old"), "moved", true);
    done.await.unwrap();
    let (_, claude) = operator::agent_token(&st, "moved", "Claude").await.unwrap();
    let issue = get("/api/v1/issues/TRK-1", &claude).await;
    assert_eq!(issue["title"], "Carried over");
    assert_eq!(issue["comments"][0]["body"], "kept comment");
    assert_eq!(issue["comments"][0]["author"], "Claude");
    // Numbering goes on, and the agent can write in every team.
    for (team, id) in [("TRK", "TRK-2"), ("GEN", "GEN-1")] {
        let body = json!({"team": team, "title": "next"});
        assert_eq!(
            post("/api/v1/issues", &claude, body).await["identifier"],
            id
        );
    }
    let again = operator::adopt(&st, &pool, Some("old"), "moved", true).await;
    let said = format!("{again:?}");
    assert!(said.contains("already"), "{said}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn markdown_stored_as_plain_text_is_formatted_once(pool: PgPool) {
    use model::{ModelKind, richtext};
    use sync_server::Store;
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    let bus: Arc<dyn Bus> = Arc::new(MemoryBus::default());
    let st = state_from_pool(cfg, pool.clone(), bus, None).unwrap();
    let app = router(st.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        let svc = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum::serve(l, svc).await.unwrap()
    });
    let http = reqwest::Client::new();
    let post = async |path: &str, token: &str, body: Value| -> Value {
        let r = http
            .post(format!("{base}{path}"))
            .bearer_auth(token)
            .json(&body);
        let r = r.send().await.unwrap();
        assert!(r.status().is_success(), "{path}: {}", r.status());
        r.json().await.unwrap()
    };
    let login = post("/auth/dev-login", "", json!({"email": "a@x.test"})).await;
    let session = login["session_token"].as_str().unwrap().to_string();
    let made = post(
        "/workspaces",
        &session,
        json!({"name": "md", "slug": "md", "team_key": "TRK"}),
    )
    .await;
    let ws: uuid::Uuid = made["id"].as_str().unwrap().parse().unwrap();
    let (_, agent) = operator::agent_token(&st, "md", "Claude").await.unwrap();
    post(
        "/api/v1/issues",
        &agent,
        json!({"team": "TRK", "title": "Old"}),
    )
    .await;
    // As it was stored before: the markdown as plain text.
    let mut read = st.store.begin(ws).await.unwrap();
    let rows = read.all().await.unwrap();
    drop(read);
    let issue = rows.iter().find(|r| r.model == ModelKind::Issue).unwrap();
    let owner = issue.id_field("creator_id").unwrap();
    let stored = match issue.fields.get("description") {
        Some(model::Value::Bytes(b)) => b.clone(),
        _ => vec![],
    };
    let (update, _) = richtext::edit(&stored, 0, 0, "## Goal\n- ship");
    let op = protocol::Op::LoroUpdate {
        model: ModelKind::Issue,
        id: issue.id,
        field: "description".into(),
        update,
    };
    let ctx = sync_server::testkit::system_ctx(ws, owner);
    st.engine
        .mutate(&ctx, sync_server::testkit::tx(vec![op]))
        .await
        .unwrap();

    let dry = operator::format_markdown(&st, "md", false).await.unwrap();
    assert!(dry[0].contains("1 descriptions to format"), "{dry:?}");
    let done = operator::format_markdown(&st, "md", true).await.unwrap();
    assert!(done[0].contains("1 descriptions formatted"), "{done:?}");
    let again = operator::format_markdown(&st, "md", true).await.unwrap();
    assert!(again[0].contains("0 descriptions formatted"), "{again:?}");
    let mut read = st.store.begin(ws).await.unwrap();
    let rows = read.all().await.unwrap();
    let issue = rows.iter().find(|r| r.model == ModelKind::Issue).unwrap();
    let Some(model::Value::Bytes(b)) = issue.fields.get("description") else {
        panic!("no description");
    };
    let layout = richtext::layout_of(b);
    assert_eq!(layout.text, "Goal\nship");
    assert_eq!(
        layout.blocks,
        [richtext::Block::H2, richtext::Block::Bullet]
    );
}

/// One agent per name given to `--agent-token` (TRK-201): another name, another agent; the same
/// name, another key of the same agent.
#[sqlx::test(migrations = "../../migrations")]
async fn the_operator_makes_one_agent_per_name(pool: PgPool) {
    let mut cfg = Config::from_env();
    cfg.dev_auth = true;
    cfg.s3 = None;
    let bus: Arc<dyn Bus> = Arc::new(MemoryBus::default());
    let st = state_from_pool(cfg, pool.clone(), bus, None).unwrap();
    let app = router(st.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let http = reqwest::Client::new();
    let login = http
        .post(format!("{base}/auth/dev-login"))
        .json(&json!({ "email": "a@x.test" }));
    let login: Value = login.send().await.unwrap().json().await.unwrap();
    let session = login["session_token"].as_str().unwrap();
    let body = json!({"name": "ops", "slug": "ops", "team_key": "OPS"});
    let r = http
        .post(format!("{base}/workspaces"))
        .bearer_auth(session)
        .json(&body);
    assert!(r.send().await.unwrap().status().is_success());

    for name in ["HomeControl App", "AwMesh", "AwMesh"] {
        operator::agent_token(&st, "ops", name).await.unwrap();
    }
    assert!(operator::agent_token(&st, "ops", "  ").await.is_err());
    let names: Vec<String> =
        sqlx::query_scalar("SELECT name FROM accounts WHERE kind = 1 ORDER BY name")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(names, ["AwMesh", "HomeControl App"]);
    let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM api_tokens WHERE kind = 'agent'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(keys, 3);
}
