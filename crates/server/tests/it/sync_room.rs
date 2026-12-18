//! Changes a client has sent are kept in memory until they are applied: only so many of them,
//! however well they compress and however often it reconnects. None is lost.
use crate::support::*;
use model::*;
use protocol::{Op, ServerMsg, Transaction};
use serde_json::json;
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

fn rename(team: Uuid, name: &str) -> Transaction {
    sync_server::transaction(vec![Op::Update {
        model: ModelKind::Team,
        id: team,
        fields: [("name".to_string(), Value::Str(name.into()))].into(),
    }])
}

/// The answers to the first of `txs`, in order, until the server closes: how many there were.
async fn answered(socket: &mut Socket, txs: &[Transaction]) -> usize {
    for (i, tx) in txs.iter().enumerate() {
        match socket.answer().await {
            Some(ServerMsg::Ack { tx_id, .. } | ServerMsg::Nack { tx_id, .. }) => {
                assert_eq!(tx_id, tx.tx_id, "answer {i}")
            }
            _ => return i,
        }
    }
    txs.len()
}

#[sqlx::test(migrations = "../../migrations")]
async fn what_waits_for_the_engine_is_bounded_and_none_of_it_is_lost(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let token = srv.sign_in(&mail, "ada@room.test").await;
    let (status, made) = srv
        .call(
            reqwest::Method::POST,
            "/workspaces",
            Some(&token),
            Some(json!({ "name": "room", "slug": "room", "team_name": "Eng", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let team: Uuid = text(&made["team_id"]).parse().unwrap();
    let tip: i64 =
        sqlx::query_scalar("SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1")
            .bind(ws)
            .fetch_one(&pool)
            .await
            .unwrap();
    // 30 changes of 8 MiB each once inflated, a few hundred bytes each as sent, then a real one.
    let wide = "a".repeat(8 << 20);
    let mut txs: Vec<Transaction> = (0..30).map(|_| rename(team, &wide)).collect();
    txs.push(rename(team, "Renamed"));

    // Nothing in this workspace can commit, so what is taken stays in the queue.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM workspace_sync_state WHERE workspace_id = $1 FOR UPDATE")
        .bind(ws)
        .execute(&mut *held)
        .await
        .unwrap();
    let mut socket = srv.live_socket(ws, &token, tip).await;
    socket.send_all(&txs).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    // Another connection gets no more room.
    let mut again = srv.live_socket(ws, &token, tip).await;
    again.send_all(&txs[..1]).await;
    assert_eq!(answered(&mut again, &txs[..1]).await, 0);
    held.rollback().await.unwrap();

    let taken = answered(&mut socket, &txs).await;
    assert_eq!(taken, 9, "80 MiB of room");
    // The client sends the rest again, as often as it takes.
    let mut done = taken;
    while done < txs.len() {
        let tip: i64 = sqlx::query_scalar(
            "SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1",
        )
        .bind(ws)
        .fetch_one(&pool)
        .await
        .unwrap();
        let mut socket = srv.live_socket(ws, &token, tip).await;
        socket.send_all(&txs[done..]).await;
        let taken = answered(&mut socket, &txs[done..]).await;
        assert!(taken > 0, "no progress after {done}");
        done += taken;
    }
    let path = format!("/api/v1/teams?workspace={ws}");
    let (_, teams) = srv
        .call(reqwest::Method::GET, &path, Some(&token), None)
        .await;
    assert!(teams.to_string().contains("\"Renamed\""), "{teams}");
}

/// Closing instead would have the client send it again for ever.
#[sqlx::test(migrations = "../../migrations")]
async fn a_change_that_can_never_be_taken_is_answered(pool: PgPool) {
    let (srv, mail) = server(pool.clone(), |_| {}).await;
    let token = srv.sign_in(&mail, "ada@room.test").await;
    let (status, made) = srv
        .call(
            reqwest::Method::POST,
            "/workspaces",
            Some(&token),
            Some(json!({ "name": "room", "slug": "room", "team_name": "Eng", "team_key": "ENG" })),
        )
        .await;
    assert_eq!(status, 200, "{made}");
    let ws: Uuid = text(&made["id"]).parse().unwrap();
    let team: Uuid = text(&made["team_id"]).parse().unwrap();
    let tip: i64 =
        sqlx::query_scalar("SELECT last_sync_id FROM workspace_sync_state WHERE workspace_id = $1")
            .bind(ws)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut wide = rename(team, "Wide");
    if let Op::Update { fields, .. } = &mut wide.ops[0] {
        fields.extend((0..700_000).map(|i| (i.to_string(), Value::Null)));
    }
    let txs = [wide, rename(team, "Renamed")];
    let mut socket = srv.live_socket(ws, &token, tip).await;
    socket.send_all(&txs).await;
    match socket.answer().await {
        Some(ServerMsg::Nack { tx_id, .. }) => assert_eq!(tx_id, txs[0].tx_id),
        other => panic!("{other:?}"),
    }
    match socket.answer().await {
        Some(ServerMsg::Ack { tx_id, .. }) => assert_eq!(tx_id, txs[1].tx_id),
        other => panic!("{other:?}"),
    }
}
