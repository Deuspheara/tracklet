//! Two labels cannot take the same name (TRK-468), and the duplicates made before that rule keep
//! working. Scenarios run on the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const TAKEN: &str = "a label with that name already exists";

struct Ctx {
    e: Arc<Engine>,
    w: World,
    other: Uuid,
    bob: Uuid,
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store,
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let bob = Uuid::now_v7();
    add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[w.team]).await;
    let other = Uuid::now_v7();
    let ops = default_team_ops(other, "Other", "OTH", 0, &[w.owner]);
    let made = e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap();
    assert!(matches!(made, ServerMsg::Ack { .. }), "{made:?}");
    Ctx { e, w, other, bob }
}

fn label(id: Uuid, team: Option<Uuid>, name: &str) -> Op {
    let row = Label {
        id,
        team_id: team,
        name: name.into(),
        color: "#fff".into(),
    };
    Op::Insert {
        model: ModelKind::Label,
        id,
        fields: row.to_fields(),
    }
}

fn set(id: Uuid, field: &str, value: &str) -> Op {
    let mut fields = Fields::new();
    fields.insert(field.into(), Value::Str(value.into()));
    Op::Update {
        model: ModelKind::Label,
        id,
        fields,
    }
}

impl Ctx {
    /// `None` when the write went through, else why it was refused.
    async fn refused(&self, ctx: AuthCtx, ops: Vec<Op>) -> Option<String> {
        match self.e.mutate(&ctx, tx(ops)).await.unwrap() {
            ServerMsg::Ack { .. } => None,
            ServerMsg::Nack { error, .. } => Some(error),
            other => panic!("unexpected {other:?}"),
        }
    }
    async fn by(&self, user: Uuid, op: Op) -> Option<String> {
        self.refused(user_ctx(self.w.ws, user), vec![op]).await
    }
    async fn add(&self, team: Option<Uuid>, name: &str) -> Option<String> {
        self.by(self.w.owner, label(Uuid::now_v7(), team, name))
            .await
    }
}

async fn a_taken_name_is_refused(store: Arc<dyn Store>) {
    let c = setup(store).await;
    let taken = Some(TAKEN.to_string());
    let (team, other) = (Some(c.w.team), Some(c.other));

    assert_eq!(c.add(None, "Bug").await, None);
    for (scope, name) in [(None, "Bug"), (None, " bUG "), (team, "bug")] {
        assert_eq!(c.add(scope, name).await, taken, "{scope:?} {name:?}");
    }

    // Two teams may each have their own, which then blocks the workspace one.
    assert_eq!(c.add(team, "Ops").await, None);
    assert_eq!(c.add(other, "Ops").await, None);
    assert_eq!(c.add(team, "ops").await, taken);
    assert_eq!(c.add(None, "OPS").await, taken);

    // A rename is held to the same rule; a change of case or colour is not a new name.
    let id = Uuid::now_v7();
    assert_eq!(c.by(c.w.owner, label(id, None, "Docs")).await, None);
    assert_eq!(c.by(c.w.owner, set(id, "name", "BUG")).await, taken);
    assert_eq!(c.by(c.w.owner, set(id, "name", "DOCS")).await, None);
    assert_eq!(c.by(c.w.owner, set(id, "color", "#000")).await, None);

    // Two in one transaction: the second sees the first, and nothing of it is kept.
    let twice = vec![
        label(Uuid::now_v7(), None, "Twin"),
        label(Uuid::now_v7(), None, "twin"),
    ];
    let ctx = user_ctx(c.w.ws, c.w.owner);
    assert_eq!(c.refused(ctx, twice).await, taken);
    assert_eq!(c.add(None, "Twin").await, None);
}

async fn existing_duplicates_keep_working(store: Arc<dyn Store>) {
    let c = setup(store).await;
    let (first, second) = (Uuid::now_v7(), Uuid::now_v7());
    // Written by the server itself, as a pair made before the rule would be.
    let pair = vec![label(first, None, "Bug"), label(second, None, "Bug")];
    let system = system_ctx(c.w.ws, c.w.owner);
    assert_eq!(c.refused(system, pair).await, None);

    assert_eq!(c.by(c.w.owner, set(first, "color", "#000")).await, None);
    assert_eq!(c.by(c.w.owner, set(first, "name", "bug")).await, None);
    assert_eq!(c.by(c.w.owner, set(second, "name", "Defect")).await, None);
}

async fn a_hidden_label_takes_no_name_from_a_member(store: Arc<dyn Store>) {
    let c = setup(store).await;
    assert_eq!(c.add(Some(c.other), "Secret").await, None);
    // Refusing would tell bob what a team they are not in calls its labels.
    let mine = label(Uuid::now_v7(), None, "Secret");
    assert_eq!(c.by(c.bob, mine).await, None);
}

macro_rules! scenarios {
    ($($mem:ident, $pg:ident => $run:ident;)*) => {$(
        #[test]
        fn $mem() {
            block_on($run(Arc::new(MemStore::new())));
        }
        #[sqlx::test(migrations = "../../migrations")]
        async fn $pg(pool: PgPool) {
            $run(Arc::new(PgStore::new(pool))).await;
        }
    )*};
}

scenarios! {
    a_taken_label_name_is_refused, pg_a_taken_label_name_is_refused => a_taken_name_is_refused;
    duplicate_labels_keep_working, pg_duplicate_labels_keep_working => existing_duplicates_keep_working;
    a_hidden_label_takes_no_name, pg_a_hidden_label_takes_no_name => a_hidden_label_takes_no_name_from_a_member;
}
