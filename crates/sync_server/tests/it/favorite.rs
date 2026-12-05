//! Favorites: private to their person, one per thing, gone with the person.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

#[test]
fn a_favorite_is_its_persons_own_and_one_per_thing() {
    block_on(async {
        let store = MemStore::new();
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            Arc::new(ManualClock::default()),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        let run = async |op| {
            let r = e.mutate(&ctx, tx(vec![op])).await.unwrap();
            matches!(r, ServerMsg::Ack { .. })
        };
        let model = ModelKind::Favorite;
        let row = |id, user_id, kind, target_id| Favorite {
            id,
            user_id,
            kind,
            target_id,
            label: "Atlas".into(),
            created_at: 1,
        };
        let insert = |row: Favorite| Op::Insert {
            model,
            id: row.id,
            fields: row.to_fields(),
        };
        let thing = Uuid::now_v7();
        let id = favorite_id(w.owner, thing);
        // Its id says whose it is and what it names.
        let wrong = row(Uuid::now_v7(), w.owner, FAVORITE_PROJECT, thing);
        assert!(!run(insert(wrong)).await);
        // Nobody keeps something in someone else's name.
        let other = Uuid::now_v7();
        let theirs = row(favorite_id(other, thing), other, FAVORITE_PROJECT, thing);
        assert!(!run(insert(theirs)).await);
        let unknown = row(id, w.owner, 99, thing);
        assert!(!run(insert(unknown)).await);

        assert!(run(insert(row(id, w.owner, FAVORITE_PROJECT, thing))).await);
        // Kept twice (two devices) is once.
        assert!(run(insert(row(id, w.owner, FAVORITE_PROJECT, thing))).await);
        let kept = store.get(w.ws, model, id).await.unwrap().unwrap();
        assert_eq!(kept.groups.len(), 1, "private to one person");

        let point = |id, target| Op::Update {
            model,
            id,
            fields: [("target_id".to_string(), Value::Id(target))].into(),
        };
        // A favorite cannot be turned into another thing; the bar's project can.
        assert!(!run(point(id, Uuid::now_v7())).await);
        let bar = favorite_bar_id(w.owner);
        assert!(run(insert(row(bar, w.owner, FAVORITE_BAR, thing))).await);
        assert!(run(point(bar, Uuid::now_v7())).await);

        // Let go of twice is once.
        assert!(run(Op::Delete { model, id }).await);
        assert!(run(Op::Delete { model, id }).await);
        assert!(store.get(w.ws, model, id).await.unwrap().is_none());
    });
}
