//! Writing only what was read: a transaction with expectations is refused when a row changed
//! meanwhile, and repeating an applied one answers as before. And asking whether a person may
//! change a row. Memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

fn ack(m: ServerMsg) {
    assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
}

async fn scenario(store: Arc<dyn Store>) {
    let e = Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    );
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let owner = user_ctx(w.ws, w.owner);
    let issue = Uuid::now_v7();
    let insert = Op::Insert {
        model: ModelKind::Issue,
        id: issue,
        fields: new_issue_fields(w.team, w.states[1], w.owner, "Before", "a0"),
    };
    ack(e.mutate(&owner, tx(vec![insert])).await.unwrap());
    let rename = |to: &str| {
        tx(vec![Op::Update {
            model: ModelKind::Issue,
            id: issue,
            fields: [("title".to_string(), Value::Str(to.into()))].into(),
        }])
    };
    let read = async || {
        store
            .get(w.ws, ModelKind::Issue, issue)
            .await
            .unwrap()
            .unwrap()
    };
    let expect = |fields: Option<Fields>, id: Uuid| Expect {
        model: ModelKind::Issue,
        id,
        fields,
    };

    // As read: applied. The same transaction again answers the same, though the row moved on.
    let seen = read().await.fields;
    let first = rename("After");
    let expected = vec![expect(Some(seen.clone()), issue)];
    ack(e
        .mutate_expecting(&owner, first.clone(), expected.clone())
        .await
        .unwrap());
    ack(e.mutate_expecting(&owner, first, expected).await.unwrap());
    assert_eq!(read().await.str("title"), "After");

    // Read before the change: refused, and nothing written.
    let stale = e
        .mutate_expecting(&owner, rename("Stale"), vec![expect(Some(seen), issue)])
        .await
        .unwrap();
    assert!(
        matches!(&stale, ServerMsg::Nack { error, .. } if error == CHANGED_SINCE),
        "{stale:?}"
    );
    assert_eq!(read().await.str("title"), "After");
    // A row that was to be absent, and one that is there.
    let absent = vec![expect(None, Uuid::now_v7())];
    ack(e
        .mutate_expecting(&owner, rename("Absent"), absent)
        .await
        .unwrap());
    let there = e
        .mutate_expecting(&owner, rename("No"), vec![expect(None, issue)])
        .await
        .unwrap();
    assert!(matches!(there, ServerMsg::Nack { .. }));

    // Rights, without writing.
    assert!(
        e.check_update(&owner, ModelKind::Issue, issue)
            .await
            .is_ok()
    );
    let stranger = user_ctx(w.ws, Uuid::now_v7());
    assert!(
        e.check_update(&stranger, ModelKind::Issue, issue)
            .await
            .is_err()
    );
    let guest = Uuid::now_v7();
    add_user(&e, &w, guest, "gil", ROLE_GUEST, &[w.team]).await;
    let guest = user_ctx(w.ws, guest);
    assert!(
        e.check_update(&guest, ModelKind::Issue, issue)
            .await
            .is_err()
    );
    let mut reader = owner.clone();
    reader.scopes = reader.scopes.without(sync_server::Scope::Write);
    assert!(
        e.check_update(&reader, ModelKind::Issue, issue)
            .await
            .is_err()
    );
    assert_eq!(read().await.str("title"), "Absent");
}

#[test]
fn expectations_hold_in_memory() {
    block_on(scenario(Arc::new(MemStore::default())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn expectations_hold_in_postgres(pool: PgPool) {
    scenario(Arc::new(PgStore::new(pool))).await;
}
