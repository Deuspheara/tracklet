//! Triage intake: who lands in a team's queue, and what takes an issue out of it.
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
    member: Uuid,
    agent: Uuid,
    outsider: Uuid,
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
        let (member, agent, outsider) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        add_user(&e, &w, member, "member", ROLE_MEMBER, &[w.team]).await;
        add_user(&e, &w, outsider, "outsider", ROLE_ADMIN, &[]).await;
        let ops = user_ops(agent, "agent", USER_AGENT, ROLE_MEMBER, &[w.team]);
        e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap();
        Ctx {
            e,
            store,
            w,
            member,
            agent,
            outsider,
        }
    }

    async fn run(&self, actor: Uuid, op: Op) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, actor), tx(vec![op]))
            .await
            .unwrap()
    }

    async fn enable(&self) {
        let id = team_triage_id(self.w.team);
        let row = TeamTriage {
            id,
            team_id: self.w.team,
            enabled: true,
            require_priority: false,
        };
        let r = self
            .run(
                self.w.owner,
                Op::Insert {
                    model: ModelKind::TeamTriage,
                    id,
                    fields: row.to_fields(),
                },
            )
            .await;
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }

    async fn file(&self, actor: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let fields = new_issue_fields(self.w.team, self.w.states[1], actor, "x", "a0");
        let r = self
            .run(
                actor,
                Op::Insert {
                    model: ModelKind::Issue,
                    id,
                    fields,
                },
            )
            .await;
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        id
    }

    async fn queued(&self, issue: Uuid) -> bool {
        self.store
            .get(self.w.ws, ModelKind::IssueTriage, issue_triage_id(issue))
            .await
            .unwrap()
            .is_some()
    }
}

#[test]
fn agents_and_outsiders_land_in_triage_members_do_not() {
    block_on(async {
        let c = Ctx::new().await;
        let before = c.file(c.agent).await;
        assert!(!c.queued(before).await, "off until switched on");
        c.enable().await;
        for (actor, waits) in [
            (c.agent, true),
            (c.outsider, true),
            (c.member, false),
            (c.w.owner, false),
        ] {
            let issue = c.file(actor).await;
            assert_eq!(c.queued(issue).await, waits);
        }
    });
}

#[test]
fn a_status_change_takes_an_issue_out_and_the_mark_goes_with_a_deleted_issue() {
    block_on(async {
        let c = Ctx::new().await;
        c.enable().await;
        let (moved, gone) = (c.file(c.agent).await, c.file(c.agent).await);
        let mut fields = Fields::new();
        fields.insert("priority".into(), Value::Int(1));
        let update = |fields: Fields| Op::Update {
            model: ModelKind::Issue,
            id: moved,
            fields,
        };
        c.run(c.member, update(fields)).await;
        assert!(c.queued(moved).await, "a priority is not a decision");
        let mut fields = Fields::new();
        fields.insert("state_id".into(), Value::Id(c.w.states[2]));
        c.run(c.member, update(fields)).await;
        assert!(!c.queued(moved).await);
        c.run(
            c.agent,
            Op::Delete {
                model: ModelKind::Issue,
                id: gone,
            },
        )
        .await;
        assert!(!c.queued(gone).await);
    });
}
