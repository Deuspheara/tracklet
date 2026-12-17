//! `IssueTemplate`: who may write one, what it may name, what a delete does to it, and delivery
//! to builds that do not know it. Scenarios run on the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
    other: Uuid,
    bob: Uuid,
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let bob = Uuid::now_v7();
    add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[w.team]).await;
    let other = Uuid::now_v7();
    let ops = default_team_ops(other, "Other", "OTH", 0, &[w.owner]);
    ack(e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap());
    Ctx {
        e,
        store,
        w,
        other,
        bob,
    }
}

fn ack(m: ServerMsg) {
    assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
}

fn nack(m: ServerMsg) -> String {
    match m {
        ServerMsg::Nack { error, .. } => error,
        other => panic!("expected Nack, got {other:?}"),
    }
}

fn template(team: Option<Uuid>) -> IssueTemplate {
    IssueTemplate {
        id: Uuid::now_v7(),
        team_id: team,
        name: "Bug".into(),
        title: "Bug: ".into(),
        description: "Steps".into(),
        priority: 2,
        state_id: None,
        assignee_id: None,
        label_ids: vec![],
        project_id: None,
        estimate: None,
        sub_issues: "Reproduce".into(),
        created_at: 0,
    }
}

impl Ctx {
    async fn send(&self, user: Uuid, op: Op) -> ServerMsg {
        let ctx = user_ctx(self.w.ws, user);
        self.e.mutate(&ctx, tx(vec![op])).await.unwrap()
    }
    async fn add(&self, user: Uuid, t: &IssueTemplate) -> ServerMsg {
        self.send(
            user,
            Op::Insert {
                model: ModelKind::IssueTemplate,
                id: t.id,
                fields: t.to_fields(),
            },
        )
        .await
    }
    async fn get(&self, id: Uuid) -> Option<IssueTemplate> {
        self.store
            .get(self.w.ws, ModelKind::IssueTemplate, id)
            .await
            .unwrap()
            .and_then(|r| r.to_entity())
    }
    async fn label(&self, team: Option<Uuid>) -> Uuid {
        let id = Uuid::now_v7();
        let l = Label {
            id,
            team_id: team,
            // Names are not shared (TRK-468).
            name: id.to_string(),
            color: "#fff".into(),
        };
        ack(self
            .send(
                self.w.owner,
                Op::Insert {
                    model: ModelKind::Label,
                    id: l.id,
                    fields: l.to_fields(),
                },
            )
            .await);
        l.id
    }
}

/// Members write templates of their teams and of the workspace; nobody else's team.
async fn authz_scenario(c: Ctx) {
    let mine = template(Some(c.w.team));
    ack(c.add(c.bob, &mine).await);
    ack(c.add(c.bob, &template(None)).await);
    nack(c.add(c.bob, &template(Some(c.other))).await);
    let guest = Uuid::now_v7();
    add_user(&c.e, &c.w, guest, "guest", ROLE_GUEST, &[c.w.team]).await;
    nack(c.add(guest, &template(Some(c.w.team))).await);
    // the owner of a template cannot move it between teams
    let mut f = Fields::new();
    f.insert("team_id".into(), Value::Id(c.other));
    let moved = Op::Update {
        model: ModelKind::IssueTemplate,
        id: mine.id,
        fields: f,
    };
    assert!(nack(c.send(c.w.owner, moved).await).contains("immutable"));
    // another team reads only the workspace one
    let eve = Uuid::now_v7();
    add_user(&c.e, &c.w, eve, "eve", ROLE_MEMBER, &[c.other]).await;
    let rows = c.e.bootstrap(&user_ctx(c.w.ws, eve)).await.unwrap().2;
    let seen: Vec<_> = rows
        .iter()
        .filter(|r| r.model == ModelKind::IssueTemplate)
        .collect();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].id_field("team_id").is_none());
}

/// A template names only what an issue of its scope could use.
async fn references_scenario(c: Ctx) {
    let ours = c.label(Some(c.w.team)).await;
    let theirs = c.label(Some(c.other)).await;
    let shared = c.label(None).await;
    let mut t = template(Some(c.w.team));
    t.state_id = Some(c.w.states[1]);
    t.label_ids = vec![ours, shared];
    ack(c.add(c.w.owner, &t).await);
    let mut wrong = template(Some(c.other));
    wrong.state_id = Some(c.w.states[1]);
    assert!(nack(c.add(c.w.owner, &wrong).await).contains("status"));
    let mut wrong = template(None);
    wrong.state_id = Some(c.w.states[1]);
    assert!(nack(c.add(c.w.owner, &wrong).await).contains("status"));
    for team in [Some(c.w.team), None] {
        let mut wrong = template(team);
        wrong.label_ids = vec![theirs];
        assert!(nack(c.add(c.w.owner, &wrong).await).contains("label"));
    }
    let mut f = Fields::new();
    f.insert("label_ids".into(), Value::Ids(vec![theirs]));
    let relabel = Op::Update {
        model: ModelKind::IssueTemplate,
        id: t.id,
        fields: f,
    };
    nack(c.send(c.w.owner, relabel).await);

    // deleting what it names detaches it
    for (model, id) in [
        (ModelKind::Label, ours),
        (ModelKind::WorkflowState, c.w.states[1]),
    ] {
        ack(c.send(c.w.owner, Op::Delete { model, id }).await);
    }
    let left = c.get(t.id).await.unwrap();
    assert_eq!((left.state_id, left.label_ids), (None, vec![shared]));
    // an edited template still lets go of what is deleted later
    let mut f = Fields::new();
    f.insert("name".into(), Value::Str("renamed".into()));
    let rename = Op::Update {
        model: ModelKind::IssueTemplate,
        id: t.id,
        fields: f,
    };
    ack(c.send(c.w.owner, rename).await);
    let label = ModelKind::Label;
    ack(c
        .send(
            c.w.owner,
            Op::Delete {
                model: label,
                id: shared,
            },
        )
        .await);
    assert!(c.get(t.id).await.unwrap().label_ids.is_empty());
}

/// A team's templates go with the team.
async fn team_delete_scenario(c: Ctx) {
    let t = template(Some(c.other));
    ack(c.add(c.w.owner, &t).await);
    let states = c
        .store
        .by_index(c.w.ws, ModelKind::WorkflowState, "team_id", c.other)
        .await
        .unwrap();
    let members = c
        .store
        .by_index(c.w.ws, ModelKind::Membership, "team_id", c.other)
        .await
        .unwrap();
    for r in states.into_iter().chain(members) {
        ack(c
            .send(
                c.w.owner,
                Op::Delete {
                    model: r.model,
                    id: r.id,
                },
            )
            .await);
    }
    let team = Op::Delete {
        model: ModelKind::Team,
        id: c.other,
    };
    ack(c.send(c.w.owner, team).await);
    assert!(
        c.get(t.id).await.is_none(),
        "not turned into a workspace one"
    );
}

/// A build from before templates stays connected and is never sent one.
async fn older_client_scenario(c: Ctx) {
    let start = c.store.last_sync_id(c.w.ws).await.unwrap();
    ack(c.add(c.w.owner, &template(None)).await);
    // the release with reactions and without templates
    let previous = ClientSchema::of_hash(0x6e0f_1fcc_093e_72b8).expect("still served");
    let hello = ClientMsg::Hello {
        protocol_version: PROTOCOL_VERSION,
        schema_hash: previous.hash(),
        last_sync_id: start,
        client_id: Uuid::now_v7(),
        token: String::new(),
    };
    let owner = user_ctx(c.w.ws, c.w.owner);
    let (_, out) = Session::hello(c.e.clone(), owner, &hello)
        .await
        .expect("accepted");
    assert!(out.iter().all(|m| match m {
        ServerMsg::Delta(p) => p.actions.is_empty(),
        _ => true,
    }));
}

macro_rules! scenarios {
    ($($mem:ident, $pg:ident => $run:ident;)*) => {$(
        #[test]
        fn $mem() {
            block_on(async { $run(setup(Arc::new(MemStore::new())).await).await });
        }
        #[sqlx::test(migrations = "../../migrations")]
        async fn $pg(pool: PgPool) {
            $run(setup(Arc::new(PgStore::new(pool))).await).await;
        }
    )*};
}

scenarios! {
    members_write_templates_of_their_scope, pg_members_write_templates_of_their_scope => authz_scenario;
    templates_name_only_their_scope, pg_templates_name_only_their_scope => references_scenario;
    templates_leave_with_their_team, pg_templates_leave_with_their_team => team_delete_scenario;
    older_clients_are_not_sent_templates, pg_older_clients_are_not_sent_templates => older_client_scenario;
}
