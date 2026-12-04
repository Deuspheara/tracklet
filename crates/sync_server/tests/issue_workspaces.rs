//! `IssueWorkspace` (TRK-208): a member sets only their own branch on an issue, any member clears
//! a stale one, guests neither; a branch git would refuse is refused; it follows its issue when the
//! issue moves team and goes with it; and a build from before it keeps syncing and is sent none.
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

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
    /// A member of the team, and a guest of it.
    member: Uuid,
    guest: Uuid,
    other: Uuid,
    issue: Uuid,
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

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let (member, guest) = (Uuid::now_v7(), Uuid::now_v7());
    add_user(&e, &w, member, "Bot", ROLE_MEMBER, &[w.team]).await;
    add_user(&e, &w, guest, "Guest", ROLE_GUEST, &[w.team]).await;
    let other = Uuid::now_v7();
    let ops = default_team_ops(other, "Other", "OTH", 0, &[w.owner, member]);
    ack(e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap());
    let issue = Uuid::now_v7();
    let f = new_issue_fields(w.team, w.states[1], w.owner, "Fix login", "a0");
    let op = Op::Insert {
        model: ModelKind::Issue,
        id: issue,
        fields: f,
    };
    ack(e
        .mutate(&user_ctx(w.ws, w.owner), tx(vec![op]))
        .await
        .unwrap());
    Ctx {
        e,
        store,
        w,
        member,
        guest,
        other,
        issue,
    }
}

impl Ctx {
    fn row(&self, issue: Uuid, team: Uuid, user: Uuid, branch: &str) -> Op {
        let id = issue_workspace_id(issue, user);
        Op::Insert {
            model: ModelKind::IssueWorkspace,
            id,
            fields: IssueWorkspace {
                id,
                team_id: team,
                issue_id: issue,
                user_id: user,
                branch: branch.into(),
                repo: String::new(),
                status: WORKSPACE_UNCOMMITTED,
                created_at: 1,
                updated_at: 1,
            }
            .to_fields(),
        }
    }

    async fn as_user(&self, user: Uuid, ops: Vec<Op>) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, user), tx(ops))
            .await
            .unwrap()
    }

    async fn rows(&self, issue: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, ModelKind::IssueWorkspace, "issue_id", issue)
            .await
            .unwrap()
    }
}

async fn only_ones_own_and_only_git_names(c: Ctx) {
    let (issue, team) = (c.issue, c.w.team);
    // Not in another's name, nor as a guest.
    let theirs = c.row(issue, team, c.w.owner, "fix/login");
    assert!(nack(c.as_user(c.member, vec![theirs]).await).contains("your own"));
    let guest = c.row(issue, team, c.guest, "fix/login");
    nack(c.as_user(c.guest, vec![guest]).await);
    // A name git would refuse, or a status that is none.
    nack(
        c.as_user(c.member, vec![c.row(issue, team, c.member, "a b")])
            .await,
    );
    let mine = c.row(issue, team, c.member, "fix/login");
    ack(c.as_user(c.member, vec![mine]).await);
    let id = issue_workspace_id(issue, c.member);
    let wrong: Fields = [("status".to_string(), Value::Int(9))].into();
    let op = Op::Update {
        model: ModelKind::IssueWorkspace,
        id,
        fields: wrong,
    };
    nack(c.as_user(c.member, vec![op]).await);
    // Not handed to someone else.
    let handed: Fields = [("user_id".to_string(), Value::Id(c.w.owner))].into();
    let op = Op::Update {
        model: ModelKind::IssueWorkspace,
        id,
        fields: handed,
    };
    nack(c.as_user(c.member, vec![op]).await);
    // The owner changes nothing of it, but clears it; a guest does not.
    let pushed: Fields = [("status".to_string(), Value::Int(WORKSPACE_PUSHED))].into();
    let op = Op::Update {
        model: ModelKind::IssueWorkspace,
        id,
        fields: pushed,
    };
    nack(c.as_user(c.w.owner, vec![op]).await);
    let gone = || Op::Delete {
        model: ModelKind::IssueWorkspace,
        id,
    };
    nack(c.as_user(c.guest, vec![gone()]).await);
    ack(c.as_user(c.w.owner, vec![gone()]).await);
    assert!(c.rows(issue).await.is_empty());
}

async fn they_follow_their_issue(c: Ctx) {
    ack(c
        .as_user(
            c.member,
            vec![c.row(c.issue, c.w.team, c.member, "fix/login")],
        )
        .await);
    let moved = Uuid::now_v7();
    let state = Uuid::new_v5(&NS, format!("{}/state/1", c.other).as_bytes());
    let f = new_issue_fields(c.other, state, c.w.owner, "Fix login", "a0");
    let ops = vec![
        Op::Insert {
            model: ModelKind::Issue,
            id: moved,
            fields: f,
        },
        Op::Delete {
            model: ModelKind::Issue,
            id: c.issue,
        },
    ];
    ack(c.as_user(c.w.owner, ops).await);
    let carried = c.rows(moved).await;
    assert_eq!(carried.len(), 1);
    assert_eq!(carried[0].id, issue_workspace_id(moved, c.member));
    assert_eq!(carried[0].str("branch"), "fix/login");
    assert_eq!(carried[0].groups, vec![c.other]);
    let delete = Op::Delete {
        model: ModelKind::Issue,
        id: moved,
    };
    ack(c.as_user(c.w.owner, vec![delete]).await);
    assert!(c.rows(moved).await.is_empty());
}

/// Every row and action a session of `hash` is sent from `start` on.
async fn sent(c: &Ctx, hash: u64, start: i64) -> Vec<ModelKind> {
    let hello = ClientMsg::Hello {
        protocol_version: PROTOCOL_VERSION,
        schema_hash: hash,
        last_sync_id: start,
        client_id: Uuid::now_v7(),
        token: String::new(),
    };
    let (_, out) = Session::hello(c.e.clone(), user_ctx(c.w.ws, c.w.owner), &hello)
        .await
        .expect("accepted");
    out.into_iter()
        .flat_map(|m| match m {
            ServerMsg::Delta(p) => p.actions,
            _ => vec![],
        })
        .map(|a| a.model)
        .collect()
}

async fn an_older_build_keeps_syncing_and_is_sent_none_of_them(c: Ctx) {
    let start = c.store.last_sync_id(c.w.ws).await.unwrap();
    ack(c
        .as_user(
            c.member,
            vec![c.row(c.issue, c.w.team, c.member, "fix/login")],
        )
        .await);
    let before = ALL_METAS
        .iter()
        .position(|m| m.kind == ModelKind::IssueWorkspace)
        .expect("registered");
    let hash = compute_schema_hash(&ALL_METAS[..before]);
    let previous = ClientSchema::of_hash(hash).expect("still served");
    assert!(previous.knows(ModelKind::ExternalLink) && !previous.knows(ModelKind::IssueWorkspace));
    assert!(
        !sent(&c, hash, start)
            .await
            .contains(&ModelKind::IssueWorkspace)
    );
    assert!(
        sent(&c, SCHEMA_HASH, start)
            .await
            .contains(&ModelKind::IssueWorkspace)
    );
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    only_ones_own_and_only_git_names(setup(store()).await).await;
    they_follow_their_issue(setup(store()).await).await;
    an_older_build_keeps_syncing_and_is_sent_none_of_them(setup(store()).await).await;
}

#[test]
fn issue_workspaces_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn issue_workspaces_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
