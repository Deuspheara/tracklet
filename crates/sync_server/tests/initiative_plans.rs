//! Sub-initiatives, initiative priority and labels: what the server keeps consistent.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

struct Ctx {
    e: Engine,
    store: MemStore,
    w: World,
}

impl Ctx {
    async fn new() -> Ctx {
        let store = MemStore::new();
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            Arc::new(ManualClock::default()),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        Ctx { e, store, w }
    }

    async fn try_run(&self, op: Op) -> bool {
        let ctx = user_ctx(self.w.ws, self.w.owner);
        let r = self.e.mutate(&ctx, tx(vec![op])).await.unwrap();
        matches!(r, ServerMsg::Ack { .. })
    }

    async fn initiative(&self) -> Uuid {
        let id = Uuid::now_v7();
        let row = Initiative {
            id,
            name: "i".into(),
            summary: String::new(),
            description: String::new(),
            status: INITIATIVE_PROPOSED,
            owner_id: None,
            target_date: None,
            color: "#000000".into(),
            created_at: 1,
            archived_at: None,
        };
        assert!(self.try_run(insert(ModelKind::Initiative, row)).await);
        id
    }

    /// Whether `child` could be put under `parent`.
    async fn nest(&self, child: Uuid, parent: Uuid) -> bool {
        let row = InitiativePlan {
            id: initiative_plan_id(child),
            initiative_id: child,
            parent_id: Some(parent),
            priority: 0,
            label_ids: vec![],
        };
        self.try_run(insert(ModelKind::InitiativePlan, row)).await
    }

    async fn plan(&self, initiative: Uuid) -> Option<Row> {
        let id = initiative_plan_id(initiative);
        let model = ModelKind::InitiativePlan;
        self.store.get(self.w.ws, model, id).await.unwrap()
    }
}

fn insert<E: Entity>(model: ModelKind, row: E) -> Op {
    Op::Insert {
        model,
        id: row.id(),
        fields: row.to_fields(),
    }
}

#[test]
fn initiatives_never_form_a_loop() {
    block_on(async {
        let c = Ctx::new().await;
        let (a, b, d) = (
            c.initiative().await,
            c.initiative().await,
            c.initiative().await,
        );
        assert!(!c.nest(a, a).await);
        assert!(c.nest(b, a).await);
        assert!(c.nest(d, b).await);
        assert!(!c.nest(a, d).await);
        // The same through an update of an existing plan.
        assert!(c.nest(a, c.initiative().await).await);
        let back = Op::Update {
            model: ModelKind::InitiativePlan,
            id: initiative_plan_id(a),
            fields: [("parent_id".to_string(), Value::Id(d))].into(),
        };
        assert!(!c.try_run(back).await);
    });
}

#[test]
fn nesting_stops_at_the_deepest_level_counting_what_hangs_below() {
    block_on(async {
        let c = Ctx::new().await;
        let mut chain = vec![c.initiative().await];
        for _ in 1..MAX_INITIATIVE_DEPTH {
            let next = c.initiative().await;
            assert!(c.nest(next, *chain.last().unwrap()).await);
            chain.push(next);
        }
        let extra = c.initiative().await;
        assert!(!c.nest(extra, *chain.last().unwrap()).await);
        // The top of the full chain cannot move under another one either.
        assert!(!c.nest(chain[0], extra).await);
        // One level up there is still room.
        assert!(c.nest(extra, chain[MAX_INITIATIVE_DEPTH - 2]).await);
    });
}

#[test]
fn deleting_a_parent_moves_its_children_up_and_a_plan_goes_with_its_initiative() {
    block_on(async {
        let c = Ctx::new().await;
        let (parent, child) = (c.initiative().await, c.initiative().await);
        assert!(c.nest(child, parent).await);
        let delete = |id| Op::Delete {
            model: ModelKind::Initiative,
            id,
        };
        assert!(c.try_run(delete(parent)).await);
        let kept = c.plan(child).await.expect("the child keeps its plan");
        assert_eq!(kept.id_field("parent_id"), None);
        assert!(c.try_run(delete(child)).await);
        assert!(c.plan(child).await.is_none());
    });
}

#[test]
fn a_plan_has_the_id_of_its_initiative_and_a_known_priority() {
    block_on(async {
        let c = Ctx::new().await;
        let i = c.initiative().await;
        let row = |id, priority| InitiativePlan {
            id,
            initiative_id: i,
            parent_id: None,
            priority,
            label_ids: vec![],
        };
        let model = ModelKind::InitiativePlan;
        assert!(!c.try_run(insert(model, row(Uuid::now_v7(), 1))).await);
        assert!(
            !c.try_run(insert(model, row(initiative_plan_id(i), 9)))
                .await
        );
        assert!(
            c.try_run(insert(model, row(initiative_plan_id(i), 1)))
                .await
        );
    });
}
