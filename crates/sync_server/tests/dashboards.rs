//! Dashboards: who may make them and what the server refuses.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

#[test]
fn a_dashboard_is_made_in_ones_own_name_and_stays_small() {
    block_on(async {
        let e = Engine::new(
            Arc::new(MemStore::new()),
            Arc::new(MemoryBus::new()),
            Arc::new(ManualClock::default()),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let ctx = user_ctx(w.ws, w.owner);
        let row = |creator_id, tiles: String| {
            let id = Uuid::now_v7();
            let row = Dashboard {
                id,
                name: "Health".into(),
                tiles,
                creator_id,
                created_at: 1,
            };
            Op::Insert {
                model: ModelKind::Dashboard,
                id,
                fields: row.to_fields(),
            }
        };
        let run = async |op| {
            let r = e.mutate(&ctx, tx(vec![op])).await.unwrap();
            matches!(r, ServerMsg::Ack { .. })
        };
        assert!(run(row(w.owner, "[]".into())).await);
        assert!(!run(row(Uuid::now_v7(), "[]".into())).await);
        assert!(!run(row(w.owner, "x".repeat(MAX_DASHBOARD_BYTES + 1))).await);
    });
}
