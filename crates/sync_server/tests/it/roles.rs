//! A member deletes only what they created, nobody changes the work of a team they are not in,
//! and someone removed leaves every team. Runs on the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const NOT_YOURS: &str = "only the person who created this";
const HIDDEN: &str = "a team you are not in";

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
    /// Two members and an admin of the first team.
    mel: Uuid,
    max: Uuid,
    ada: Uuid,
    /// A team only the workspace owner is in.
    hidden: Uuid,
}

impl Ctx {
    async fn run(&self, who: Uuid, ops: Vec<Op>) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, who), tx(ops))
            .await
            .unwrap()
    }

    async fn ok(&self, who: Uuid, ops: Vec<Op>) {
        let m = self.run(who, ops).await;
        assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
    }

    async fn refused(&self, who: Uuid, ops: Vec<Op>, why: &str) {
        match self.run(who, ops).await {
            ServerMsg::Nack { error, .. } => assert!(error.contains(why), "{error}"),
            other => panic!("expected a refusal ({why}), got {other:?}"),
        }
    }

    async fn there(&self, model: ModelKind, id: Uuid) -> bool {
        self.store
            .get(self.w.ws, model, id)
            .await
            .unwrap()
            .is_some()
    }

    async fn project(&self, who: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let fields = Project {
            id,
            name: "Launch".into(),
            summary: String::new(),
            state: 0,
            lead_id: None,
            start_date: None,
            target_date: None,
            color: "#5b6ee1".into(),
            archived_at: None,
        }
        .to_fields();
        self.ok(who, vec![insert(ModelKind::Project, id, fields)])
            .await;
        id
    }

    async fn label(&self, who: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let fields = Label {
            id,
            team_id: None,
            name: format!("label {id}"),
            color: "#5b6ee1".into(),
        }
        .to_fields();
        self.ok(who, vec![insert(ModelKind::Label, id, fields)])
            .await;
        id
    }

    async fn initiative(&self, who: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let fields = Initiative {
            id,
            name: "Grow".into(),
            summary: String::new(),
            description: String::new(),
            status: INITIATIVE_ACTIVE,
            owner_id: None,
            target_date: None,
            color: "#26b5ce".into(),
            created_at: 0,
            archived_at: None,
        }
        .to_fields();
        self.ok(who, vec![insert(ModelKind::Initiative, id, fields)])
            .await;
        id
    }

    fn issue_op(&self, who: Uuid, team: Uuid, state: Uuid, id: Uuid, title: &str) -> Op {
        let fields = new_issue_fields(team, state, who, title, "a0");
        insert(ModelKind::Issue, id, fields)
    }

    async fn issue(&self, who: Uuid, team: Uuid, state: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        self.ok(who, vec![self.issue_op(who, team, state, id, "A task")])
            .await;
        id
    }

    async fn state_of(&self, team: Uuid) -> Uuid {
        let mut tx = self.store.begin(self.w.ws).await.unwrap();
        let states = tx
            .find(ModelKind::WorkflowState, "team_id", team)
            .await
            .unwrap();
        states[0].id
    }
}

fn insert(model: ModelKind, id: Uuid, mut fields: Fields) -> Op {
    fields.insert("id".into(), Value::Id(id));
    Op::Insert { model, id, fields }
}

fn delete(model: ModelKind, id: Uuid) -> Op {
    Op::Delete { model, id }
}

fn set(model: ModelKind, id: Uuid, field: &str, value: Value) -> Op {
    Op::Update {
        model,
        id,
        fields: [(field.to_string(), value)].into_iter().collect(),
    }
}

fn trash(team: Uuid, issue: Uuid) -> Op {
    let id = issue_trash_id(issue);
    let fields = IssueTrash {
        id,
        team_id: team,
        issue_id: issue,
        deleted_at: 0,
    }
    .to_fields();
    insert(ModelKind::IssueTrash, id, fields)
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let (mel, max, ada) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    add_user(&e, &w, mel, "mel", ROLE_MEMBER, &[w.team]).await;
    add_user(&e, &w, max, "max", ROLE_MEMBER, &[w.team]).await;
    add_user(&e, &w, ada, "ada", ROLE_ADMIN, &[w.team]).await;
    let c = Ctx {
        e,
        store,
        hidden: Uuid::now_v7(),
        w,
        mel,
        max,
        ada,
    };
    let ops = default_team_ops(c.hidden, "Hidden", "HID", 0, &[c.w.owner]);
    let m =
        c.e.mutate(&system_ctx(c.w.ws, c.w.owner), tx(ops))
            .await
            .unwrap();
    assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
    c
}

async fn a_member_deletes_only_their_own(c: Ctx) {
    let (project, label) = (c.project(c.mel).await, c.label(c.mel).await);
    let initiative = c.initiative(c.mel).await;
    let issue = c.issue(c.mel, c.w.team, c.w.states[0]).await;
    let archive = Op::Archive {
        model: ModelKind::Initiative,
        id: initiative,
    };
    for op in [
        delete(ModelKind::Project, project),
        delete(ModelKind::Label, label),
        delete(ModelKind::Initiative, initiative),
        archive.clone(),
        set(
            ModelKind::Initiative,
            initiative,
            "archived_at",
            Value::Int(5),
        ),
        delete(ModelKind::Issue, issue),
        trash(c.w.team, issue),
        delete(ModelKind::WorkflowState, c.w.states[1]),
    ] {
        c.refused(c.max, vec![op], NOT_YOURS).await;
    }
    // Editing what others made stays open to members.
    let renamed = set(
        ModelKind::Project,
        project,
        "name",
        Value::Str("New".into()),
    );
    c.ok(c.max, vec![renamed]).await;
    // Their own, they delete.
    c.ok(c.mel, vec![trash(c.w.team, issue)]).await;
    c.ok(c.mel, vec![archive]).await;
    c.ok(c.mel, vec![delete(ModelKind::Project, project)]).await;
    c.ok(c.mel, vec![delete(ModelKind::Label, label)]).await;
    // An admin deletes anything.
    let other = c.project(c.mel).await;
    c.ok(c.ada, vec![delete(ModelKind::Project, other)]).await;
    assert!(!c.there(ModelKind::Project, other).await);
}

async fn a_move_is_not_a_deletion(c: Ctx) {
    // Max is in both teams, Mel made the issue.
    let both = Uuid::now_v7();
    let ops = default_team_ops(both, "Both", "BTH", 0, &[c.max, c.mel]);
    c.ok(c.ada, ops).await;
    let issue = c.issue(c.mel, c.w.team, c.w.states[0]).await;
    let copy = Uuid::now_v7();
    let state = c.state_of(both).await;
    // The copy is filed under the mover; the engine gives it back its maker.
    c.ok(
        c.max,
        vec![
            c.issue_op(c.max, both, state, copy, "A task"),
            delete(ModelKind::Issue, issue),
        ],
    )
    .await;
    c.refused(c.max, vec![trash(both, copy)], NOT_YOURS).await;
    // One copy moves one issue: a second delete is a deletion.
    let (first, second) = (
        c.issue(c.mel, c.w.team, c.w.states[0]).await,
        c.issue(c.mel, c.w.team, c.w.states[0]).await,
    );
    let ops = vec![
        c.issue_op(c.max, both, state, Uuid::now_v7(), "A task"),
        delete(ModelKind::Issue, first),
        delete(ModelKind::Issue, second),
    ];
    c.refused(c.max, ops, NOT_YOURS).await;
    assert!(c.there(ModelKind::Issue, first).await);
    // A copy that is gone, trashed or never written moves nothing.
    let gone = Uuid::now_v7();
    let decoy = c.issue_op(c.max, both, state, gone, "A task");
    let ops = vec![
        decoy,
        delete(ModelKind::Issue, first),
        delete(ModelKind::Issue, gone),
    ];
    c.refused(c.max, ops, NOT_YOURS).await;
    let trashed = Uuid::now_v7();
    let ops = vec![
        c.issue_op(c.max, both, state, trashed, "A task"),
        delete(ModelKind::Issue, first),
        trash(both, trashed),
    ];
    c.refused(c.max, ops, NOT_YOURS).await;
    let there = c.issue(c.max, both, state).await;
    let ops = vec![
        c.issue_op(c.max, both, state, there, "A task"),
        delete(ModelKind::Issue, first),
    ];
    c.refused(c.max, ops, "already exists").await;
    assert!(c.there(ModelKind::Issue, first).await);
}

async fn a_team_one_is_not_in_is_left_alone(c: Ctx) {
    let state = c.state_of(c.hidden).await;
    let secret = c.issue(c.w.owner, c.hidden, state).await;
    let (project, label) = (c.project(c.ada).await, c.label(c.ada).await);
    let labels = set(
        ModelKind::Issue,
        secret,
        "label_ids",
        Value::Ids(vec![label]),
    );
    let planned = set(ModelKind::Issue, secret, "project_id", Value::Id(project));
    c.ok(c.w.owner, vec![labels, planned]).await;
    // Deleting either would rewrite the issue, even for an admin.
    c.refused(c.ada, vec![delete(ModelKind::Label, label)], HIDDEN)
        .await;
    c.refused(c.ada, vec![delete(ModelKind::Project, project)], HIDDEN)
        .await;
    // Nor does an admin write it, comment on it, or tie an issue to it.
    for op in [
        set(ModelKind::Issue, secret, "title", Value::Str("x".into())),
        delete(ModelKind::Issue, secret),
    ] {
        c.refused(c.ada, vec![op], "row not visible to you").await;
    }
    let trashed = vec![trash(c.hidden, secret)];
    c.refused(c.ada, trashed, "references a missing").await;
    let mine = c.issue(c.ada, c.w.team, c.w.states[0]).await;
    let under = set(ModelKind::Issue, mine, "parent_id", Value::Id(secret));
    c.refused(c.ada, vec![under], "references a missing").await;
    // Deleting the workspace is the owner's alone.
    let space = delete(ModelKind::Workspace, c.w.ws);
    c.refused(c.ada, vec![space], "only the owner").await;
    // Whoever is in the team does all of it.
    c.ok(c.w.owner, vec![delete(ModelKind::Label, label)]).await;
}

async fn removal_leaves_every_team(c: Ctx) {
    let seat = Uuid::new_v5(&NS, format!("{}/ws", c.max).as_bytes());
    let in_team = Uuid::new_v5(&NS, format!("{}/member/{}", c.w.team, c.max).as_bytes());
    c.ok(c.ada, vec![delete(ModelKind::Membership, seat)]).await;
    assert!(!c.there(ModelKind::Membership, in_team).await);
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    a_member_deletes_only_their_own(setup(store()).await).await;
    a_move_is_not_a_deletion(setup(store()).await).await;
    a_team_one_is_not_in_is_left_alone(setup(store()).await).await;
    removal_leaves_every_team(setup(store()).await).await;
}

#[test]
fn roles_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn roles_on_postgres(pool: PgPool) {
    all(|| Arc::new(PgStore::new(pool.clone()))).await;
}
