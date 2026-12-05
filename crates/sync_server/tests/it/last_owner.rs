//! A workspace always keeps an owner (TRK-196): the last owner can be neither demoted nor
//! removed, by themself or by anyone, alone or in a transaction with other changes, and a refused
//! transaction changes nothing. Owners still demote other owners while one is left, hand over in
//! one transaction, and the server itself (deleting a workspace) is free. Every write path (sync,
//! the web's records, the server) reaches these rules through `Engine::mutate`.
//! Scenarios run on the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const KEEP: &str = "a workspace must keep an owner";

fn ack(m: ServerMsg) {
    assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
}

fn nack(m: ServerMsg) -> String {
    match m {
        ServerMsg::Nack { error, .. } => error,
        other => panic!("expected Nack, got {other:?}"),
    }
}

/// The id of `user`'s workspace membership.
fn seat(user: Uuid) -> Uuid {
    Uuid::new_v5(&NS, format!("{user}/ws").as_bytes())
}

fn set_role(user: Uuid, role: i64) -> Op {
    Op::Update {
        model: ModelKind::Membership,
        id: seat(user),
        fields: [("role".to_string(), Value::Int(role))]
            .into_iter()
            .collect(),
    }
}

fn leave(user: Uuid) -> Op {
    Op::Delete {
        model: ModelKind::Membership,
        id: seat(user),
    }
}

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
    /// Another person, an admin.
    bea: Uuid,
}

impl Ctx {
    async fn as_user(&self, who: Uuid, ops: Vec<Op>) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, who), tx(ops))
            .await
            .unwrap()
    }

    async fn role(&self, user: Uuid) -> Option<i64> {
        let row = self
            .store
            .get(self.w.ws, ModelKind::Membership, seat(user))
            .await
            .unwrap();
        row.map(|r| r.int("role"))
    }
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let bea = Uuid::now_v7();
    add_user(&e, &w, bea, "Bea", ROLE_ADMIN, &[w.team]).await;
    Ctx { e, store, w, bea }
}

async fn the_last_owner_stays(c: Ctx) {
    let ada = c.w.owner;
    // Alone, Ada can neither step down nor leave.
    for op in [
        set_role(ada, ROLE_ADMIN),
        set_role(ada, ROLE_MEMBER),
        leave(ada),
    ] {
        let why = nack(c.as_user(ada, vec![op]).await);
        assert!(why.contains(KEEP), "{why}");
    }
    // Nor with other changes in the same transaction: nothing of it is kept.
    let why = nack(
        c.as_user(
            ada,
            vec![set_role(c.bea, ROLE_MEMBER), set_role(ada, ROLE_ADMIN)],
        )
        .await,
    );
    assert!(why.contains(KEEP), "{why}");
    assert_eq!(c.role(c.bea).await, Some(ROLE_ADMIN));
    assert_eq!(c.role(ada).await, Some(ROLE_OWNER));
    // An admin does not touch an owner at all.
    let why = nack(c.as_user(c.bea, vec![set_role(ada, ROLE_ADMIN)]).await);
    assert!(why.contains("only owners manage owners"), "{why}");

    // Handing over in one transaction keeps an owner: allowed.
    ack(c
        .as_user(
            ada,
            vec![set_role(c.bea, ROLE_OWNER), set_role(ada, ROLE_ADMIN)],
        )
        .await);
    assert_eq!(
        (c.role(ada).await, c.role(c.bea).await),
        (Some(ROLE_ADMIN), Some(ROLE_OWNER))
    );
    // Bea is now the last owner: nobody removes her, nor does she leave.
    let why = nack(c.as_user(c.bea, vec![leave(c.bea)]).await);
    assert!(why.contains(KEEP), "{why}");
    // With two owners, one demotes or removes the other.
    ack(c.as_user(c.bea, vec![set_role(ada, ROLE_OWNER)]).await);
    ack(c.as_user(ada, vec![set_role(c.bea, ROLE_MEMBER)]).await);
    ack(c.as_user(ada, vec![set_role(c.bea, ROLE_OWNER)]).await);
    ack(c.as_user(ada, vec![leave(c.bea)]).await);
    assert_eq!(c.role(c.bea).await, None);
    // Both owners at once: refused.
    let back = Op::Insert {
        model: ModelKind::Membership,
        id: seat(c.bea),
        fields: Membership {
            id: seat(c.bea),
            user_id: c.bea,
            team_id: None,
            role: ROLE_OWNER,
        }
        .to_fields(),
    };
    ack(c.as_user(ada, vec![back]).await);
    let why = nack(
        c.as_user(
            c.bea,
            vec![set_role(ada, ROLE_ADMIN), set_role(c.bea, ROLE_ADMIN)],
        )
        .await,
    );
    assert!(why.contains(KEEP), "{why}");
    assert_eq!(
        (c.role(ada).await, c.role(c.bea).await),
        (Some(ROLE_OWNER), Some(ROLE_OWNER))
    );
}

async fn the_server_itself_is_free(c: Ctx) {
    // Deleting a workspace takes every membership, the owner's last (`erase_workspace`).
    let r =
        c.e.mutate(
            &system_ctx(c.w.ws, Uuid::nil()),
            tx(vec![leave(c.bea), leave(c.w.owner)]),
        )
        .await
        .unwrap();
    ack(r);
    assert_eq!(c.role(c.w.owner).await, None);
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    the_last_owner_stays(setup(store()).await).await;
    the_server_itself_is_free(setup(store()).await).await;
}

#[test]
fn last_owner_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn last_owner_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
