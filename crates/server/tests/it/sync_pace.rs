//! A client sending faster than its allowance is slowed down, never refused: installed apps drop
//! a refused change for good.
use crate::support;
use futures::stream::{FuturesUnordered, StreamExt};
use model::*;
use protocol::{Op, RejectReason, ServerMsg, Transaction};
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use uuid::Uuid;

/// Ada's workspace with one issue, on a server taking `rate` changes a second (twice that at once).
struct Rig {
    srv: support::Srv,
    mail: support::Mailbox,
    token: String,
    ws: Uuid,
    issue: Uuid,
    tip: i64,
}

async fn rig(pool: PgPool, rate: f64) -> Rig {
    let (srv, mail) = support::server(pool.clone(), |c| c.rate_limit_per_sec = rate).await;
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
    Rig {
        srv,
        mail,
        token,
        ws,
        issue,
        tip,
    }
}

impl Rig {
    /// Renames of the issue to "1", "2" and so on.
    fn renames(&self, n: usize) -> Vec<Transaction> {
        (1..=n)
            .map(|n| {
                sync_server::transaction(vec![Op::Update {
                    model: ModelKind::Issue,
                    id: self.issue,
                    fields: Fields::from([("title".to_string(), Value::Str(n.to_string()))]),
                }])
            })
            .collect()
    }

    async fn socket(&self) -> support::Socket {
        self.srv.live_socket(self.ws, &self.token, self.tip).await
    }

    async fn title(&self, token: &str) -> String {
        let path = format!("/api/v1/issues/ENG-1?workspace={}", self.ws);
        let (status, read) = self.srv.call(Method::GET, &path, Some(token), None).await;
        assert_eq!(status, 200, "{read}");
        support::text(&read["title"])
    }
}

/// The sync allowance of a session kept used up: while this lives, whatever it sends next waits,
/// unless the whole test process stops for most of the time one change takes to be allowed.
struct Exhausted {
    stop: Arc<AtomicBool>,
    drain: Option<std::thread::JoinHandle<()>>,
}

impl Exhausted {
    fn new(rig: &Rig) -> Self {
        let limiter = rig.srv.state.limiter.clone();
        // The key the gateway counts sync changes under.
        let key = [b"sync:".as_slice(), &server::state::hash_token(&rig.token)].concat();
        let drain = move || while limiter.allow_n(&key, 0.1) {};
        drain();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        // A thread of its own, so that a busy test runtime does not delay it.
        let drain = std::thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                drain();
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        Exhausted {
            stop,
            drain: Some(drain),
        }
    }
}

impl Drop for Exhausted {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(drain) = self.drain.take() {
            let _ = drain.join();
        }
    }
}

fn acked(answer: &ServerMsg, tx: &Transaction) -> bool {
    matches!(answer, ServerMsg::Ack { tx_id, .. } if *tx_id == tx.tx_id)
}

#[sqlx::test(migrations = "../../migrations")]
async fn changes_sent_too_fast_are_all_applied_in_order(pool: PgPool) {
    let rig = rig(pool, 20.0).await;
    let txs = rig.renames(60);
    let answers = rig.socket().await.pipeline(&txs).await;
    for (answer, tx) in answers.iter().zip(&txs) {
        assert!(acked(answer, tx), "{answer:?}");
    }
    // At once: the sync used up its own allowance, not the one of HTTP calls.
    assert_eq!(rig.title(&rig.token).await, "60");
}

#[sqlx::test(migrations = "../../migrations")]
async fn with_no_place_left_what_was_applied_is_answered_before_closing(pool: PgPool) {
    // A burst of 2, then one a second.
    let rig = rig(pool, 1.0).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (status, me) = rig
        .srv
        .call(Method::GET, "/me", Some(&rig.token), None)
        .await;
    assert_eq!(status, 200, "{me}");
    let account: Uuid = support::text(&me["id"]).parse().unwrap();
    let places: Vec<_> = std::iter::from_fn(|| rig.srv.state.limiter.hold(account))
        .take(100)
        .collect();
    assert_eq!(places.len(), 4);

    // For the two connections opened below.
    tokio::time::sleep(Duration::from_secs(2)).await;

    // One more than the burst: nothing is left unread when the server closes, which could reset
    // the connection and lose the answers on their way.
    let txs = rig.renames(3);
    let mut socket = rig.socket().await;
    socket.send_all(&txs).await;
    let mut applied = 0;
    while let Some(answer) = socket.answer().await {
        assert!(acked(&answer, &txs[applied]), "{answer:?}");
        applied += 1;
    }
    assert_eq!(applied, 2);

    // Sent again on a new connection, as the client does, nothing is missing.
    drop(places);
    let mut socket = rig.socket().await;
    let answers = socket.pipeline(&txs[applied..]).await;
    for (answer, tx) in answers.iter().zip(&txs[applied..]) {
        assert!(acked(answer, tx), "{answer:?}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn of_many_connections_over_the_allowance_only_a_few_wait(pool: PgPool) {
    let rig = rig(pool, 1.0).await;
    let mut sockets = vec![];
    for _ in 0..6 {
        // Opening a connection takes from the allowance of HTTP calls.
        tokio::time::sleep(Duration::from_secs(1)).await;
        sockets.push((rig.socket().await, rig.renames(1)));
    }
    let exhausted = Exhausted::new(&rig);
    for (socket, txs) in &mut sockets {
        socket.send_all(txs).await;
    }
    let mut answers: FuturesUnordered<_> = sockets
        .iter_mut()
        .map(|(socket, txs)| async { (socket.answer().await, &txs[0]) })
        .collect();
    // Four places: two connections are closed while the other four wait.
    for _ in 0..2 {
        let (answer, _) = answers.next().await.unwrap();
        assert!(answer.is_none(), "{answer:?}");
    }
    drop(exhausted);
    while let Some((answer, tx)) = answers.next().await {
        let answer = answer.expect("a connection that waited was closed");
        assert!(acked(&answer, tx), "{answer:?}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_change_held_back_is_not_applied_after_sign_out(pool: PgPool) {
    // A burst of 2: the connection and the sign-out.
    let rig = rig(pool, 1.0).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let txs = rig.renames(2);
    let mut socket = rig.socket().await;
    socket.pipeline(&txs[..1]).await;
    let exhausted = Exhausted::new(&rig);
    socket.send_all(&txs[1..]).await;
    // Time for the server to read it; it cannot apply it before the allowance comes back.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (status, out) = rig
        .srv
        .call(Method::POST, "/auth/sign-out", Some(&rig.token), None)
        .await;
    assert_eq!(status, 200, "{out}");
    drop(exhausted);
    assert!(
        socket
            .rejected_within(Duration::from_secs(5), RejectReason::Unauthorized)
            .await
    );
    let again = rig.srv.sign_in(&rig.mail, "ada@example.com").await;
    assert_eq!(rig.title(&again).await, "1");
}
