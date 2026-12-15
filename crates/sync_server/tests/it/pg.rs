//! Integration tests against a real Postgres (`DATABASE_URL`, e.g. `just up`).
use crate::common;
use bus::MemoryBus;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

fn engine(pool: PgPool) -> (Arc<Engine>, PgStore) {
    let (e, s, _) = engine_bus(pool);
    (e, s)
}

fn engine_bus(pool: PgPool) -> (Arc<Engine>, PgStore, MemoryBus) {
    let store = PgStore::new(pool);
    let bus = MemoryBus::new();
    (
        Arc::new(Engine::new(
            Arc::new(store.clone()),
            Arc::new(bus.clone()),
            Arc::new(SystemClock),
        )),
        store,
        bus,
    )
}

fn issue_tx(w: &World, actor: Uuid, title: &str) -> (Uuid, Transaction) {
    let id = Uuid::now_v7();
    let f = new_issue_fields(w.team, w.states[1], actor, title, &fracindex::first());
    (
        id,
        tx(vec![Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: f,
        }]),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn pipeline_roundtrip_idempotency_and_atomicity(pool: PgPool) {
    let (e, store) = engine(pool);
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let ctx = user_ctx(w.ws, w.owner);
    let (id, t) = issue_tx(&w, w.owner, "pg");
    let a = e.mutate(&ctx, t.clone()).await.unwrap();
    let before = store.last_sync_id(w.ws).await.unwrap();
    assert_eq!(
        e.mutate(&ctx, t).await.unwrap(),
        a,
        "replay returns the stored result"
    );
    assert_eq!(store.last_sync_id(w.ws).await.unwrap(), before);
    let row = store
        .get(w.ws, ModelKind::Issue, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.int("number"), 1);
    assert_eq!(row.groups, vec![w.team]);

    // atomic: second op invalid -> first op not persisted, and the rejection is remembered
    let (id2, t2) = issue_tx(&w, w.owner, "first");
    let mut bad = new_issue_fields(w.team, w.states[1], w.owner, "bad", "a1");
    bad.insert("priority".into(), Value::Int(42));
    let t = tx(vec![
        t2.ops[0].clone(),
        Op::Insert {
            model: ModelKind::Issue,
            id: Uuid::now_v7(),
            fields: bad,
        },
    ]);
    let r = e.mutate(&ctx, t.clone()).await.unwrap();
    assert!(matches!(r, ServerMsg::Nack { .. }));
    assert!(
        store
            .get(w.ws, ModelKind::Issue, id2)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(e.mutate(&ctx, t).await.unwrap(), r);

    // index lookups, snapshots and the log
    let by_team = store
        .by_index(w.ws, ModelKind::Issue, "team_id", w.team)
        .await
        .unwrap();
    assert_eq!(by_team.len(), 1);
    let (sid, rows) = store.snapshot(w.ws, &[w.team]).await.unwrap();
    assert_eq!(sid, store.last_sync_id(w.ws).await.unwrap());
    assert!(rows.iter().any(|r| r.model == ModelKind::Issue));
    let acts = store.actions(w.ws, 0, i64::MAX, 100_000).await.unwrap();
    assert!(
        acts.iter()
            .enumerate()
            .all(|(i, a)| a.sync_id == i as i64 + 1)
    );

    // delete removes refs and rows
    e.mutate(
        &ctx,
        tx(vec![Op::Delete {
            model: ModelKind::Issue,
            id,
        }]),
    )
    .await
    .unwrap();
    assert!(
        store
            .by_index(w.ws, ModelKind::Issue, "team_id", w.team)
            .await
            .unwrap()
            .is_empty()
    );

    // compaction raises min_retained and removes old log
    let last = store.last_sync_id(w.ws).await.unwrap();
    let n = store.compact(w.ws, last - 1).await.unwrap();
    assert!(n > 0);
    assert_eq!(store.min_retained(w.ws).await.unwrap(), last - 1);
}

/// 50 concurrent writers; a concurrent reader must never observe a gap or reordering.
#[sqlx::test(migrations = "../../migrations")]
async fn sync_ids_have_no_gaps_under_concurrent_writers(pool: PgPool) {
    let (e, store) = engine(pool);
    let w = Arc::new(create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await);
    let base = store.last_sync_id(w.ws).await.unwrap();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));

    let reader = {
        let (store, stop, ws) = (store.clone(), stop.clone(), w.ws);
        tokio::spawn(async move {
            let mut polls = 0u64;
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                let last = store.last_sync_id(ws).await.unwrap();
                let acts = store.actions(ws, 0, last, 1_000_000).await.unwrap();
                // everything up to `last` must be present and contiguous: a committed id N+1 can
                // never be visible while N is missing
                assert_eq!(acts.len() as i64, last, "gap visible below last_sync_id");
                assert!(
                    acts.iter()
                        .enumerate()
                        .all(|(i, a)| a.sync_id == i as i64 + 1)
                );
                polls += 1;
            }
            polls
        })
    };

    let mut tasks = vec![];
    for t in 0..50 {
        let (e, w) = (e.clone(), w.clone());
        tasks.push(tokio::spawn(async move {
            for i in 0..6 {
                let (_, tr) = issue_tx(&w, w.owner, &format!("w{t}-{i}"));
                let r = e.mutate(&user_ctx(w.ws, w.owner), tr).await.unwrap();
                assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
            }
        }));
    }
    for t in tasks {
        t.await.unwrap();
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let polls = reader.await.unwrap();
    assert!(polls > 0);
    let last = store.last_sync_id(w.ws).await.unwrap();
    assert_eq!(last, base + 300, "one action per issue");
    // issue numbers are unique and dense
    let issues = store
        .by_index(w.ws, ModelKind::Issue, "team_id", w.team)
        .await
        .unwrap();
    let mut nums: Vec<i64> = issues.iter().map(|r| r.int("number")).collect();
    nums.sort();
    assert_eq!(nums, (1..=300).collect::<Vec<_>>());
}

#[sqlx::test(migrations = "../../migrations")]
async fn group_commit_batch_semantics(pool: PgPool) {
    let (e, store, bus) = engine_bus(pool);
    common::batch_scenario(e, Arc::new(store), bus).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn group_commit_same_row(pool: PgPool) {
    let (e, store) = engine(pool);
    common::batch_same_row_scenario(e, Arc::new(store)).await;
}

/// Writers that pipeline bursts (so batches really form), mixed with rejections and duplicate
/// replays; a concurrent reader must still never see a gap, and ids must be monotonic per
/// writer in submission order.
#[sqlx::test(migrations = "../../migrations")]
async fn group_commit_concurrent_pipelined_writers_no_gaps(pool: PgPool) {
    let (e, store) = engine(pool);
    let w = Arc::new(create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await);
    let base = store.last_sync_id(w.ws).await.unwrap();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reader = {
        let (store, stop, ws) = (store.clone(), stop.clone(), w.ws);
        tokio::spawn(async move {
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                let last = store.last_sync_id(ws).await.unwrap();
                let acts = store.actions(ws, 0, last, 1_000_000).await.unwrap();
                assert_eq!(acts.len() as i64, last, "gap visible below last_sync_id");
                assert!(
                    acts.iter()
                        .enumerate()
                        .all(|(i, a)| a.sync_id == i as i64 + 1)
                );
            }
        })
    };
    let mut tasks = vec![];
    for t in 0..20 {
        let (e, w) = (e.clone(), w.clone());
        tasks.push(tokio::spawn(async move {
            let ctx = user_ctx(w.ws, w.owner);
            let mut acked = 0;
            for round in 0..5 {
                let mut txs = vec![];
                for i in 0..8 {
                    if i == 3 {
                        txs.push(common::invalid_issue(&w, w.owner));
                    } else {
                        txs.push(issue_tx(&w, w.owner, &format!("w{t}-{round}-{i}")).1);
                    }
                }
                txs.push(txs[0].clone()); // duplicate replay inside the burst
                let pend: Vec<_> = txs.iter().map(|x| e.submit(&ctx, x.clone())).collect();
                let mut last = 0;
                for (i, p) in pend.into_iter().enumerate() {
                    match p.wait().await.unwrap() {
                        ServerMsg::Ack { sync_id, .. } => {
                            if i != 8 {
                                assert!(sync_id > last, "submission order is commit order");
                                last = sync_id;
                                acked += 1;
                            }
                        }
                        ServerMsg::Nack { .. } => assert_eq!(i, 3),
                        m => panic!("{m:?}"),
                    }
                }
            }
            acked
        }));
    }
    let mut total = 0;
    for t in tasks {
        total += t.await.unwrap();
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    reader.await.unwrap();
    assert_eq!(total, 20 * 5 * 7);
    assert_eq!(store.last_sync_id(w.ws).await.unwrap(), base + total);
    let issues = store
        .by_index(w.ws, ModelKind::Issue, "team_id", w.team)
        .await
        .unwrap();
    let mut nums: Vec<i64> = issues.iter().map(|r| r.int("number")).collect();
    nums.sort();
    assert_eq!(
        nums,
        (1..=total).collect::<Vec<_>>(),
        "rejections burn no issue numbers"
    );
}

/// Drain of 500 pipelined transactions on one workspace, with and without group commit.
/// `cargo test -p sync_server --release --test pg drain_throughput -- --ignored --nocapture`
#[sqlx::test(migrations = "../../migrations")]
#[ignore]
async fn drain_throughput(pool: PgPool) {
    let (e, _store) = engine(pool);
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let ctx = user_ctx(w.ws, w.owner);
    for max in [1usize, 8, 64] {
        let mut e2 = (*e).clone();
        e2.max_batch = max;
        let txs: Vec<_> = (0..500)
            .map(|i| issue_tx(&w, w.owner, &format!("d{i}")).1)
            .collect();
        let t0 = std::time::Instant::now();
        let pend: Vec<_> = txs.into_iter().map(|t| e2.submit(&ctx, t)).collect();
        for p in pend {
            assert!(matches!(p.wait().await.unwrap(), ServerMsg::Ack { .. }));
        }
        println!("max_batch {max:>2}: 500 txs in {:?}", t0.elapsed());
    }
}

/// The narrower load the maintenance passes use answers what filtering everything would.
#[sqlx::test(migrations = "../../migrations")]
async fn of_kinds_matches_all_filtered(pool: PgPool) {
    let (e, store) = engine(pool);
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let kinds = [ModelKind::Team, ModelKind::WorkflowState];
    let mut tx = store.begin(w.ws).await.unwrap();
    let mut wanted = tx.all().await.unwrap();
    wanted.retain(|r| kinds.contains(&r.model));
    let found = tx.of_kinds(&kinds).await.unwrap();
    assert!(!found.is_empty());
    assert_eq!(found, wanted);
}
