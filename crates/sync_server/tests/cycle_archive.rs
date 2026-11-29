//! Archived cycles: what the server keeps consistent.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

fn insert<E: Entity>(model: ModelKind, row: E) -> Op {
    Op::Insert {
        model,
        id: row.id(),
        fields: row.to_fields(),
    }
}

#[test]
fn an_archive_belongs_to_its_cycle_and_goes_with_it() {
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
        let cycle = Uuid::now_v7();
        let row = Cycle {
            id: cycle,
            team_id: w.team,
            number: 1,
            name: "c".into(),
            starts_at: 1,
            ends_at: 2,
        };
        assert!(run(insert(ModelKind::Cycle, row)).await);
        let archive = |id| CycleArchive {
            id,
            team_id: w.team,
            cycle_id: cycle,
            archived_at: 5,
        };
        let model = ModelKind::CycleArchive;
        assert!(!run(insert(model, archive(Uuid::now_v7()))).await);
        let id = cycle_archive_id(cycle);
        assert!(run(insert(model, archive(id))).await);
        // Archiving twice (two devices) is once.
        assert!(run(insert(model, archive(id))).await);
        let delete = Op::Delete {
            model: ModelKind::Cycle,
            id: cycle,
        };
        assert!(run(delete).await);
        let left = store.get(w.ws, model, id).await.unwrap();
        assert!(left.is_none());
    });
}
