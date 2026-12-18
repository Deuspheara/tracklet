//! A client sending faster than its allowance is slowed down, never refused: installed apps drop
//! a refused change for good.
use crate::support;
use model::*;
use protocol::{Op, ServerMsg};
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn changes_sent_too_fast_are_all_applied_in_order(pool: PgPool) {
    // A burst of 40, then 20 a second.
    let (srv, mail) = support::server(pool.clone(), |c| c.rate_limit_per_sec = 20.0).await;
    let token = srv.sign_in(&mail, "ada@example.com").await;
    let body = json!({ "name": "Pace", "slug": "pace", "team_name": "Eng", "team_key": "ENG" });
    let (status, made) = srv
        .call(Method::POST, "/workspaces", Some(&token), Some(body))
        .await;
    assert_eq!(status, 200, "{made}");
    let ws: Uuid = support::text(&made["id"]).parse().unwrap();
    let body = json!({ "workspace": ws, "team": "ENG", "title": "0" });
    let (status, made) = srv
        .call(Method::POST, "/api/v1/issues", Some(&token), Some(body))
        .await;
    assert_eq!(status, 200, "{made}");
    let issue: Uuid = support::text(&made["id"]).parse().unwrap();
    let tip: i64 =
        sqlx::query_scalar("SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1")
            .bind(ws)
            .fetch_one(&pool)
            .await
            .unwrap();

    let mut socket = srv.live_socket(ws, &token, tip).await;
    let txs: Vec<_> = (1..=60)
        .map(|n| {
            sync_server::transaction(vec![Op::Update {
                model: ModelKind::Issue,
                id: issue,
                fields: Fields::from([("title".to_string(), Value::Str(n.to_string()))]),
            }])
        })
        .collect();
    let answers = socket.pipeline(&txs).await;
    for (answer, tx) in answers.iter().zip(&txs) {
        assert!(
            matches!(answer, ServerMsg::Ack { tx_id, .. } if *tx_id == tx.tx_id),
            "{answer:?}"
        );
    }
    // The same allowance serves this read: let it fill again.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let (status, read) = srv
        .call(
            Method::GET,
            &format!("/api/v1/issues/ENG-1?workspace={ws}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!((status, &read["title"]), (200, &json!("60")), "{read}");
}
