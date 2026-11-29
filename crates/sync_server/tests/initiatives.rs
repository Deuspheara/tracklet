//! Initiatives: who may write them, what a membership may name, what a delete takes along, and
//! delivery to builds that do not know them. Scenarios run on the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

/// The release with issue templates and without initiatives.
const BEFORE_INITIATIVES: u64 = 0xf4a2_6a00_b550_e017;

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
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
    Ctx { e, store, w, bob }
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

fn insert<E: Entity>(e: &E) -> Op {
    Op::Insert {
        model: E::META.kind,
        id: e.id(),
        fields: e.to_fields(),
    }
}

fn delete(model: ModelKind, id: Uuid) -> Op {
    Op::Delete { model, id }
}

fn initiative(owner: Option<Uuid>) -> Initiative {
    Initiative {
        id: Uuid::now_v7(),
        name: "Grow".into(),
        summary: String::new(),
        description: String::new(),
        status: INITIATIVE_PLANNED,
        owner_id: owner,
        target_date: None,
        color: "#26b5ce".into(),
        created_at: 0,
        archived_at: None,
    }
}

fn project() -> Project {
    Project {
        id: Uuid::now_v7(),
        name: "Onboarding".into(),
        summary: String::new(),
        state: 0,
        lead_id: None,
        start_date: None,
        target_date: None,
        color: "#5b6ee1".into(),
        archived_at: None,
    }
}

fn link(initiative: Uuid, project: Uuid) -> InitiativeProject {
    InitiativeProject {
        id: initiative_project_id(initiative, project),
        initiative_id: initiative,
        project_id: project,
    }
}

fn update_of(initiative: Uuid, author: Uuid) -> InitiativeUpdate {
    InitiativeUpdate {
        id: Uuid::now_v7(),
        initiative_id: initiative,
        author_id: author,
        health: 1,
        body: "Slipping".into(),
        created_at: 0,
    }
}

impl Ctx {
    async fn send(&self, user: Uuid, op: Op) -> ServerMsg {
        let ctx = user_ctx(self.w.ws, user);
        self.e.mutate(&ctx, tx(vec![op])).await.unwrap()
    }
    async fn row(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }
    /// An initiative of bob's with one project in it.
    async fn linked(&self) -> (Initiative, Project) {
        let (i, p) = (initiative(Some(self.bob)), project());
        ack(self.send(self.bob, insert(&i)).await);
        ack(self.send(self.bob, insert(&p)).await);
        ack(self.send(self.bob, insert(&link(i.id, p.id))).await);
        (i, p)
    }
}

/// Members write initiatives and memberships, guests only read them, updates are signed.
async fn authz_scenario(c: Ctx) {
    let (i, p) = c.linked().await;
    let guest = Uuid::now_v7();
    add_user(&c.e, &c.w, guest, "guest", ROLE_GUEST, &[c.w.team]).await;
    nack(c.send(guest, insert(&initiative(None))).await);
    nack(
        c.send(
            guest,
            delete(ModelKind::InitiativeProject, link(i.id, p.id).id),
        )
        .await,
    );
    let rows = c.e.bootstrap(&user_ctx(c.w.ws, guest)).await.unwrap().2;
    assert!(rows.iter().any(|r| r.model == ModelKind::Initiative));

    let update = update_of(i.id, c.bob);
    assert!(nack(c.send(c.w.owner, insert(&update)).await).contains("author"));
    ack(c.send(c.bob, insert(&update)).await);
    let eve = Uuid::now_v7();
    add_user(&c.e, &c.w, eve, "eve", ROLE_MEMBER, &[c.w.team]).await;
    nack(
        c.send(eve, delete(ModelKind::InitiativeUpdate, update.id))
            .await,
    );

    // A membership names rows that exist, and keeps naming them.
    let missing = link(i.id, Uuid::now_v7());
    assert!(nack(c.send(c.bob, insert(&missing)).await).contains("project_id"));
    let other = project();
    ack(c.send(c.bob, insert(&other)).await);
    let mut f = Fields::new();
    f.insert("project_id".into(), Value::Id(other.id));
    let repoint = Op::Update {
        model: ModelKind::InitiativeProject,
        id: link(i.id, p.id).id,
        fields: f,
    };
    assert!(nack(c.send(c.bob, repoint).await).contains("immutable"));
    let mut forged = link(i.id, other.id);
    forged.id = Uuid::now_v7();
    assert!(nack(c.send(c.bob, insert(&forged)).await).contains("derive"));
}

/// Adding the same project twice (two devices) converges instead of refusing the second.
async fn repeated_membership_scenario(c: Ctx) {
    let (i, p) = c.linked().await;
    let before = c.store.last_sync_id(c.w.ws).await.unwrap();
    ack(c.send(c.w.owner, insert(&link(i.id, p.id))).await);
    assert_eq!(c.store.last_sync_id(c.w.ws).await.unwrap(), before);
    let gone = delete(ModelKind::InitiativeProject, link(i.id, p.id).id);
    ack(c.send(c.bob, gone.clone()).await);
    ack(c.send(c.w.owner, gone).await);
}

/// Deleting a project or an initiative takes its memberships; archiving takes nothing.
async fn cascade_scenario(c: Ctx) {
    let (i, p) = c.linked().await;
    let link_id = link(i.id, p.id).id;
    let archive = Op::Archive {
        model: ModelKind::Initiative,
        id: i.id,
    };
    ack(c.send(c.bob, archive).await);
    assert!(c.row(ModelKind::InitiativeProject, link_id).await.is_some());
    ack(c.send(c.bob, delete(ModelKind::Project, p.id)).await);
    assert!(c.row(ModelKind::InitiativeProject, link_id).await.is_none());
    assert!(c.row(ModelKind::Initiative, i.id).await.is_some());

    let (i, p) = c.linked().await;
    let update = update_of(i.id, c.bob);
    ack(c.send(c.bob, insert(&update)).await);
    // Another member's update does not stop the delete.
    ack(c.send(c.w.owner, delete(ModelKind::Initiative, i.id)).await);
    assert!(
        c.row(ModelKind::InitiativeProject, link(i.id, p.id).id)
            .await
            .is_none()
    );
    assert!(
        c.row(ModelKind::InitiativeUpdate, update.id)
            .await
            .is_none()
    );
    assert!(c.row(ModelKind::Project, p.id).await.is_some());
}

/// Removing an owner from the workspace leaves the initiative without one.
async fn owner_leaves_scenario(c: Ctx) {
    let eve = Uuid::now_v7();
    add_user(&c.e, &c.w, eve, "eve", ROLE_MEMBER, &[]).await;
    let i = initiative(Some(eve));
    ack(c.send(c.bob, insert(&i)).await);
    let system = system_ctx(c.w.ws, c.w.owner);
    ack(c
        .e
        .mutate(&system, tx(vec![delete(ModelKind::User, eve)]))
        .await
        .unwrap());
    let left = c.row(ModelKind::Initiative, i.id).await.unwrap();
    assert_eq!(left.id_field("owner_id"), None);
}

/// A build from before initiatives stays connected and is never sent one.
async fn older_client_scenario(c: Ctx) {
    let start = c.store.last_sync_id(c.w.ws).await.unwrap();
    c.linked().await;
    let previous = ClientSchema::of_hash(BEFORE_INITIATIVES).expect("still served");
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
    let sent: Vec<ModelKind> = out
        .iter()
        .filter_map(|m| match m {
            ServerMsg::Delta(p) => Some(p.actions.iter().map(|a| a.model)),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(sent, vec![ModelKind::Project]);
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
    members_write_initiatives, pg_members_write_initiatives => authz_scenario;
    a_membership_added_twice_converges, pg_a_membership_added_twice_converges => repeated_membership_scenario;
    deletes_take_memberships_and_updates, pg_deletes_take_memberships_and_updates => cascade_scenario;
    initiatives_outlive_their_owner, pg_initiatives_outlive_their_owner => owner_leaves_scenario;
    older_clients_are_not_sent_initiatives, pg_older_clients_are_not_sent_initiatives => older_client_scenario;
}
