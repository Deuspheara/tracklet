//! Scenarios shared by the in-memory and Postgres test suites (the stores must agree).
#![allow(dead_code)]
use bus::{Bus, MemoryBus};
use futures::{FutureExt, StreamExt, future::join_all};
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

pub fn insert_issue(w: &World, actor: Uuid, title: &str) -> (Uuid, Transaction) {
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

pub fn invalid_issue(w: &World, actor: Uuid) -> Transaction {
    let mut f = new_issue_fields(w.team, w.states[1], actor, "bad", "a1");
    f.insert("priority".into(), Value::Int(99));
    tx(vec![Op::Insert {
        model: ModelKind::Issue,
        id: Uuid::now_v7(),
        fields: f,
    }])
}

fn issue_actions(p: &Packet) -> usize {
    p.actions
        .iter()
        .filter(|a| a.model == ModelKind::Issue)
        .count()
}

/// Several transactions queued together become one storage transaction: rejections roll back
/// only themselves (and their issue numbers), duplicates return the first result, sync_ids stay
/// contiguous in submission order, and exactly one packet covers the batch.
pub async fn batch_scenario(e: Arc<Engine>, store: Arc<dyn Store>, bus: MemoryBus) {
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let outsider = Uuid::now_v7();
    add_user(&e, &w, outsider, "outsider", ROLE_MEMBER, &[]).await;
    let owner = user_ctx(w.ws, w.owner);
    let base = store.last_sync_id(w.ws).await.unwrap();
    let mut sub = bus.subscribe(&Engine::subject(w.ws)).await.unwrap();

    let (ida, ta) = insert_issue(&w, w.owner, "a");
    let (idb, tb) = insert_issue(&w, w.owner, "b");
    let (idc, tc) = insert_issue(&w, w.owner, "c");
    let (ido, to) = insert_issue(&w, outsider, "outsider");
    let bad = invalid_issue(&w, w.owner);
    let jobs: Vec<(AuthCtx, Transaction)> = vec![
        (owner.clone(), ta.clone()),
        (owner.clone(), bad.clone()),
        (owner.clone(), ta.clone()), // duplicate inside the batch
        (owner.clone(), tb),
        (user_ctx(w.ws, outsider), to), // denied by authz
        (owner.clone(), tc),
    ];
    let pending: Vec<_> = jobs.iter().map(|(c, t)| e.submit(c, t.clone())).collect();
    let r: Vec<ServerMsg> = join_all(pending.into_iter().map(|p| p.wait()))
        .await
        .into_iter()
        .map(|r| r.unwrap())
        .collect();

    assert!(
        matches!(r[0], ServerMsg::Ack { sync_id, .. } if sync_id == base + 1),
        "{:?}",
        r[0]
    );
    assert!(matches!(r[1], ServerMsg::Nack { .. }), "{:?}", r[1]);
    assert_eq!(
        r[2], r[0],
        "duplicate in the batch returns the stored result"
    );
    assert!(
        matches!(r[3], ServerMsg::Ack { sync_id, .. } if sync_id == base + 2),
        "{:?}",
        r[3]
    );
    assert!(matches!(r[4], ServerMsg::Nack { .. }), "{:?}", r[4]);
    assert!(
        matches!(r[5], ServerMsg::Ack { sync_id, .. } if sync_id == base + 3),
        "{:?}",
        r[5]
    );

    assert_eq!(store.last_sync_id(w.ws).await.unwrap(), base + 3);
    let acts = store.actions(w.ws, 0, i64::MAX, 100_000).await.unwrap();
    assert!(
        acts.iter()
            .enumerate()
            .all(|(i, a)| a.sync_id == i as i64 + 1),
        "contiguous"
    );
    assert!(
        store
            .get(w.ws, ModelKind::Issue, ido)
            .await
            .unwrap()
            .is_none()
    );
    // the rejected transactions consumed no issue numbers
    let mut nums = vec![];
    for id in [ida, idb, idc] {
        nums.push(
            store
                .get(w.ws, ModelKind::Issue, id)
                .await
                .unwrap()
                .unwrap()
                .int("number"),
        );
    }
    assert_eq!(nums, vec![1, 2, 3]);

    // one packet for the whole batch
    let pkt: Packet = e.codec.decode(&sub.next().await.unwrap()).unwrap();
    assert_eq!((pkt.from_sync_id, pkt.to_sync_id), (base, base + 3));
    assert_eq!(issue_actions(&pkt), 3);
    assert!(
        pkt.actions
            .iter()
            .enumerate()
            .all(|(i, a)| a.sync_id == base + 1 + i as i64)
    );
    assert!(sub.next().now_or_never().is_none(), "exactly one packet");

    // rejections are remembered and replayed from a later batch
    let again = e.mutate(&owner, bad).await.unwrap();
    assert_eq!(again, r[1]);
    assert_eq!(e.mutate(&owner, ta).await.unwrap(), r[0]);
    assert_eq!(store.last_sync_id(w.ws).await.unwrap(), base + 3);
}

/// A rejection earlier in the batch must not hide or corrupt later writes to the same rows.
pub async fn batch_same_row_scenario(e: Arc<Engine>, store: Arc<dyn Store>) {
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let owner = user_ctx(w.ws, w.owner);
    let (id, t) = insert_issue(&w, w.owner, "x");
    e.mutate(&owner, t).await.unwrap();
    let upd = |title: &str, prio: i64| {
        let mut f = Fields::new();
        f.insert("title".into(), Value::Str(title.into()));
        f.insert("priority".into(), Value::Int(prio));
        tx(vec![Op::Update {
            model: ModelKind::Issue,
            id,
            fields: f,
        }])
    };
    let pend = vec![
        e.submit(&owner, upd("one", 1)),
        e.submit(&owner, upd("two", 99)), // rejected: title must not leak
        e.submit(&owner, upd("three", 3)),
    ];
    let r: Vec<_> = join_all(pend.into_iter().map(|p| p.wait())).await;
    assert!(matches!(r[0], Ok(ServerMsg::Ack { .. })));
    assert!(matches!(r[1], Ok(ServerMsg::Nack { .. })));
    assert!(matches!(r[2], Ok(ServerMsg::Ack { .. })));
    let row = store
        .get(w.ws, ModelKind::Issue, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.str("title"), "three");
    assert_eq!(row.int("priority"), 3);
}
