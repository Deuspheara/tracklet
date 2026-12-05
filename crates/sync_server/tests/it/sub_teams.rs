//! Sub-teams: what they inherit is copied and kept in step, cannot be changed there, and the
//! rules on which team may sit under which.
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

    /// As the owner, a person.
    async fn run(&self, op: Op) -> bool {
        let ctx = user_ctx(self.w.ws, self.w.owner);
        let r = self.e.mutate(&ctx, tx(vec![op])).await.unwrap();
        matches!(r, ServerMsg::Ack { .. })
    }

    /// A bare team the owner is in.
    async fn team(&self, key: &str) -> Uuid {
        let id = Uuid::now_v7();
        let team = Team {
            id,
            name: key.into(),
            key: key.into(),
            created_at: 1,
        };
        assert!(self.run(insert(ModelKind::Team, team)).await);
        let member = Uuid::now_v7();
        let row = Membership {
            id: member,
            user_id: self.w.owner,
            team_id: Some(id),
            role: ROLE_MEMBER,
        };
        assert!(self.run(insert(ModelKind::Membership, row)).await);
        id
    }

    async fn under(&self, team: Uuid, parent: Uuid, inherits: i64) -> bool {
        let row = TeamProfile {
            id: team_profile_id(team),
            team_id: team,
            parent_id: Some(parent),
            inherits,
            icon: String::new(),
            color: String::new(),
        };
        self.run(insert(ModelKind::TeamProfile, row)).await
    }

    async fn row(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }

    async fn of_team(&self, model: ModelKind, team: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, model, "team_id", team)
            .await
            .unwrap()
    }
}

fn insert<E: Entity>(model: ModelKind, row: E) -> Op {
    Op::Insert {
        model,
        id: row.id(),
        fields: row.to_fields(),
    }
}

fn rename(model: ModelKind, id: Uuid, name: &str) -> Op {
    Op::Update {
        model,
        id,
        fields: [("name".to_string(), Value::Str(name.into()))].into(),
    }
}

fn label(team: Uuid, name: &str) -> (Uuid, Op) {
    let id = Uuid::now_v7();
    let row = Label {
        id,
        team_id: Some(team),
        name: name.into(),
        color: "#000000".into(),
    };
    (id, insert(ModelKind::Label, row))
}

#[test]
fn a_sub_team_holds_copies_that_follow_the_parent() {
    block_on(async {
        let c = Ctx::new().await;
        let parent = c.w.team;
        let (bug, op) = label(parent, "bug");
        assert!(c.run(op).await);
        let child = c.team("SUB").await;
        assert!(c.under(child, parent, INHERIT_ALL).await);
        let states = c.of_team(ModelKind::WorkflowState, child).await;
        assert_eq!(states.len(), c.w.states.len());
        let copy = mirror_id(child, bug);
        let held = c.row(ModelKind::Label, copy).await.expect("copied");
        assert_eq!((held.str("name"), &held.groups), ("bug", &vec![child]));

        // An issue of the sub-team uses its copies.
        let issue = Uuid::now_v7();
        let state = mirror_id(child, c.w.states[1]);
        let mut fields = new_issue_fields(child, state, c.w.owner, "in the sub-team", "a");
        fields.insert("id".into(), Value::Id(issue));
        fields.insert("label_ids".into(), Value::Ids(vec![copy]));
        let op = Op::Insert {
            model: ModelKind::Issue,
            id: issue,
            fields,
        };
        assert!(c.run(op).await);

        // Changes and additions in the parent arrive.
        assert!(c.run(rename(ModelKind::Label, bug, "defect")).await);
        let held = c.row(ModelKind::Label, copy).await.unwrap();
        assert_eq!(held.str("name"), "defect");
        let (late, op) = label(parent, "late");
        assert!(c.run(op).await);
        assert!(
            c.row(ModelKind::Label, mirror_id(child, late))
                .await
                .is_some()
        );
        // And removals: the sub-team's issues lose the label.
        let gone = Op::Delete {
            model: ModelKind::Label,
            id: bug,
        };
        assert!(c.run(gone).await);
        assert!(c.row(ModelKind::Label, copy).await.is_none());
        let row = c.row(ModelKind::Issue, issue).await.unwrap();
        assert!(row.ids("label_ids").is_empty());
        // A status the sub-team still uses cannot leave the parent.
        let used = Op::Delete {
            model: ModelKind::WorkflowState,
            id: c.w.states[1],
        };
        assert!(!c.run(used).await);
        assert!(
            c.row(ModelKind::WorkflowState, c.w.states[1])
                .await
                .is_some()
        );
    });
}

#[test]
fn what_is_inherited_is_changed_in_the_parent_only() {
    block_on(async {
        let c = Ctx::new().await;
        let child = c.team("SUB").await;
        let (bug, op) = label(c.w.team, "bug");
        assert!(c.run(op).await);
        assert!(c.under(child, c.w.team, INHERIT_ALL).await);
        let state = mirror_id(child, c.w.states[0]);
        assert!(!c.run(rename(ModelKind::WorkflowState, state, "Mine")).await);
        let own = Uuid::now_v7();
        let row = WorkflowState {
            id: own,
            team_id: child,
            name: "Extra".into(),
            kind: STATE_TODO,
            position: "z".into(),
            color: "#000000".into(),
        };
        assert!(!c.run(insert(ModelKind::WorkflowState, row)).await);
        let copy = mirror_id(child, bug);
        assert!(!c.run(rename(ModelKind::Label, copy, "mine")).await);
        // Labels of its own stand beside the copies, and are its to change.
        let (extra, op) = label(child, "extra");
        assert!(c.run(op).await);
        assert!(c.run(rename(ModelKind::Label, extra, "extra2")).await);
    });
}

#[test]
fn only_a_new_empty_team_goes_under_a_top_level_one() {
    block_on(async {
        let c = Ctx::new().await;
        let (a, b, d) = (
            c.team("AAA").await,
            c.team("BBB").await,
            c.team("DDD").await,
        );
        // The parent cannot be itself; nothing is inherited without one.
        assert!(!c.under(a, a, 0).await);
        assert!(c.under(a, c.w.team, 0).await);
        // One level: not under a sub-team, and a parent does not become one.
        assert!(!c.under(b, a, 0).await);
        assert!(!c.under(c.w.team, d, 0).await);
        // A team with issues stays where it is.
        let issue = Uuid::now_v7();
        let state = Uuid::now_v7();
        let row = WorkflowState {
            id: state,
            team_id: b,
            name: "Todo".into(),
            kind: STATE_TODO,
            position: "a".into(),
            color: "#000000".into(),
        };
        assert!(c.run(insert(ModelKind::WorkflowState, row)).await);
        assert!(!c.under(b, d, INHERIT_STATUSES).await, "it has statuses");
        let mut fields = new_issue_fields(b, state, c.w.owner, "kept", "a");
        fields.insert("id".into(), Value::Id(issue));
        let op = Op::Insert {
            model: ModelKind::Issue,
            id: issue,
            fields,
        };
        assert!(c.run(op).await);
        assert!(!c.under(b, d, 0).await);
        let (also_parent, bad) = (
            c.row(ModelKind::TeamProfile, team_profile_id(b)).await,
            c.under(d, c.w.team, 99).await,
        );
        assert!(also_parent.is_none() && !bad);
    });
}
