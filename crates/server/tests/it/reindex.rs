//! The one-off index rebuild: rows whose references were lost are findable again, and a second
//! start does nothing.
use bus::{Bus, MemoryBus};
use model::ModelKind;
use serde_json::json;
use server::{config::Config, router, state_from_pool};
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::Store;
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn lost_references_are_rebuilt_once(pool: PgPool) {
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
    let login: serde_json::Value = http
        .post(format!("{base}/auth/dev-login"))
        .json(&json!({"email": "owner@example.test"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ws: serde_json::Value = http
        .post(format!("{base}/workspaces"))
        .bearer_auth(login["session_token"].as_str().unwrap())
        .json(&json!({"name": "HQ", "slug": "reindex-test"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ws_id: Uuid = ws["id"].as_str().unwrap().parse().unwrap();
    let team: Uuid = ws["team_id"].as_str().unwrap().parse().unwrap();
    let states = async || {
        st.store
            .by_index(ws_id, ModelKind::WorkflowState, "team_id", team)
            .await
            .unwrap()
            .len()
    };
    let before = states().await;
    assert!(before > 0);

    sqlx::query("DELETE FROM entity_refs")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(states().await, 0);
    server::reindex::run_once(&st).await.unwrap();
    assert_eq!(states().await, before);

    sqlx::query("DELETE FROM entity_refs")
        .execute(&pool)
        .await
        .unwrap();
    server::reindex::run_once(&st).await.unwrap();
    assert_eq!(states().await, 0, "a second start does not rebuild again");
}
