//! Project priority, labels and dependencies: what the server keeps consistent.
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

    async fn try_run(&self, op: Op) -> ServerMsg {
        let ctx = user_ctx(self.w.ws, self.w.owner);
        self.e.mutate(&ctx, tx(vec![op])).await.unwrap()
    }

    async fn insert<E: Entity>(&self, model: ModelKind, row: E) {
        let op = Op::Insert {
            model,
            id: row.id(),
            fields: row.to_fields(),
        };
        let r = self.try_run(op).await;
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }

    async fn project(&self) -> Uuid {
        let id = Uuid::now_v7();
        let row = Project {
            id,
            name: "p".into(),
            summary: String::new(),
            state: 0,
            lead_id: None,
            start_date: None,
            target_date: None,
            color: "#000000".into(),
            archived_at: None,
        };
        self.insert(ModelKind::Project, row).await;
        id
    }

    async fn row(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }
}

#[test]
fn plans_lose_deleted_labels_and_go_with_their_project() {
    block_on(async {
        let c = Ctx::new().await;
        let (a, b) = (c.project().await, c.project().await);
        let label = Uuid::now_v7();
        c.insert(
            ModelKind::Label,
            Label {
                id: label,
                team_id: None,
                name: "infra".into(),
                color: "#000000".into(),
            },
        )
        .await;
        let plan = project_plan_id(a);
        c.insert(
            ModelKind::ProjectPlan,
            ProjectPlan {
                id: plan,
                project_id: a,
                priority: 2,
                label_ids: vec![label],
            },
        )
        .await;
        let dep = project_dependency_id(a, b);
        c.insert(
            ModelKind::ProjectDependency,
            ProjectDependency {
                id: dep,
                project_id: b,
                blocker_id: a,
            },
        )
        .await;
        c.try_run(Op::Delete {
            model: ModelKind::Label,
            id: label,
        })
        .await;
        let kept = c.row(ModelKind::ProjectPlan, plan).await.unwrap();
        assert!(kept.ids("label_ids").is_empty());
        c.try_run(Op::Delete {
            model: ModelKind::Project,
            id: a,
        })
        .await;
        assert!(c.row(ModelKind::ProjectPlan, plan).await.is_none());
        assert!(c.row(ModelKind::ProjectDependency, dep).await.is_none());
    });
}

#[test]
fn a_project_cannot_block_itself_and_ids_follow_the_pair() {
    block_on(async {
        let c = Ctx::new().await;
        let (a, b) = (c.project().await, c.project().await);
        for (id, project_id, blocker_id) in
            [(project_dependency_id(a, a), a, a), (Uuid::now_v7(), b, a)]
        {
            let row = ProjectDependency {
                id,
                project_id,
                blocker_id,
            };
            let r = c
                .try_run(Op::Insert {
                    model: ModelKind::ProjectDependency,
                    id,
                    fields: row.to_fields(),
                })
                .await;
            assert!(matches!(r, ServerMsg::Nack { .. }), "{r:?}");
        }
    });
}
