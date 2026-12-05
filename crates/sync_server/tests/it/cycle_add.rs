//! Issues joining the current cycle when started or completed.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

#[test]
fn a_started_issue_joins_the_running_cycle_when_the_team_wants_it() {
    block_on(async {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock::default());
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        clock.0.store(100 * 86_400_000, Ordering::SeqCst);
        let ctx = user_ctx(w.ws, w.owner);
        let apply = async |op: Op| {
            let r = e.mutate(&ctx, tx(vec![op])).await.unwrap();
            assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        };
        let insert = |model, id, fields| Op::Insert { model, id, fields };
        let state = async |kind: i64| {
            for s in &w.states {
                let row = store.get(w.ws, ModelKind::WorkflowState, *s).await.unwrap();
                if row.is_some_and(|r| r.int("kind") == kind) {
                    return *s;
                }
            }
            panic!("no status of kind {kind}")
        };
        let (todo, started, done) = (
            state(STATE_TODO).await,
            state(STATE_STARTED).await,
            state(STATE_DONE).await,
        );
        let cycle = |id: Uuid, starts: i64, ends: i64| Cycle {
            id,
            team_id: w.team,
            number: 0,
            name: "c".into(),
            starts_at: starts,
            ends_at: ends,
        };
        let (past, now) = (Uuid::now_v7(), Uuid::now_v7());
        apply(insert(
            ModelKind::Cycle,
            past,
            cycle(past, 80, 93).to_fields(),
        ))
        .await;
        apply(insert(
            ModelKind::Cycle,
            now,
            cycle(now, 94, 107).to_fields(),
        ))
        .await;
        let issues: Vec<Uuid> = (0..3).map(|_| Uuid::now_v7()).collect();
        for (n, id) in issues.iter().enumerate() {
            let mut f = new_issue_fields(w.team, todo, w.owner, "t", &format!("a{n}"));
            f.insert("id".into(), Value::Id(*id));
            apply(insert(ModelKind::Issue, *id, f)).await;
        }
        let move_to = |id: Uuid, state: Uuid| Op::Update {
            model: ModelKind::Issue,
            id,
            fields: Fields::from([("state_id".to_string(), Value::Id(state))]),
        };
        let held = async |id: Uuid| {
            let row = store.get(w.ws, ModelKind::Issue, id).await.unwrap();
            row.and_then(|r| r.id_field("cycle_id"))
        };
        apply(move_to(issues[0], started)).await;
        assert_eq!(held(issues[0]).await, None, "not asked for");
        let rule = CycleAutoAdd {
            id: cycle_auto_add_id(w.team),
            team_id: w.team,
            started: true,
            completed: false,
        };
        apply(insert(ModelKind::CycleAutoAdd, rule.id, rule.to_fields())).await;
        apply(move_to(issues[1], started)).await;
        assert_eq!(held(issues[1]).await, Some(now));
        apply(move_to(issues[2], done)).await;
        assert_eq!(held(issues[2]).await, None, "completed was not asked for");
    });
}
