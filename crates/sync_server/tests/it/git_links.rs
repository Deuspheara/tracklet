//! `GitLink`: only the server writes one, it follows its issue (delete, team move), what the
//! integration does is attributed to it and notified, and older builds are sent none of it.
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
    other: Uuid,
    bob: Uuid,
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
    let bob = Uuid::now_v7();
    add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[w.team]).await;
    let other = Uuid::now_v7();
    let ops = default_team_ops(other, "Other", "OTH", 0, &[w.owner]);
    ack(e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap());
    let issue = Uuid::now_v7();
    let mut f = new_issue_fields(w.team, w.states[1], bob, "Fix login", "a0");
    f.insert("assignee_id".into(), Value::Id(bob));
    let op = Op::Insert {
        model: ModelKind::Issue,
        id: issue,
        fields: f,
    };
    ack(e.mutate(&user_ctx(w.ws, bob), tx(vec![op])).await.unwrap());
    Ctx {
        e,
        store,
        w,
        other,
        bob,
        issue,
    }
}

impl Ctx {
    fn link(&self, issue: Uuid, team: Uuid) -> GitLink {
        let source = git_source_id(self.w.ws, "acme/app", GIT_PULL_REQUEST, "7");
        GitLink {
            id: git_link_id(issue, source),
            team_id: team,
            issue_id: issue,
            source_id: source,
            kind: GIT_PULL_REQUEST,
            repo: "acme/app".into(),
            number: 7,
            reference: "fix".into(),
            title: "Fix login".into(),
            url: "https://github.com/acme/app/pull/7".into(),
            state: GIT_OPEN,
            closing: true,
            created_at: 1,
            source_updated_at: 1,
        }
    }

    fn insert(&self, l: &GitLink) -> Op {
        Op::Insert {
            model: ModelKind::GitLink,
            id: l.id,
            fields: l.to_fields(),
        }
    }

    /// As the integration writes.
    async fn github(&self, ops: Vec<Op>) -> ServerMsg {
        let ctx = system_ctx(self.w.ws, github_actor_id(self.w.ws));
        self.e.mutate(&ctx, tx(ops)).await.unwrap()
    }

    async fn rows(&self, model: ModelKind, issue: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, model, "issue_id", issue)
            .await
            .unwrap()
    }
}

async fn only_the_server_writes_links(c: Ctx) {
    let link = c.link(c.issue, c.w.team);
    for user in [c.w.owner, c.bob] {
        let m =
            c.e.mutate(&user_ctx(c.w.ws, user), tx(vec![c.insert(&link)]))
                .await
                .unwrap();
        assert!(nack(m).contains("come from GitHub"));
    }
    ack(c.github(vec![c.insert(&link)]).await);
    let delete = Op::Delete {
        model: ModelKind::GitLink,
        id: link.id,
    };
    let m =
        c.e.mutate(&user_ctx(c.w.ws, c.w.owner), tx(vec![delete]))
            .await
            .unwrap();
    assert!(nack(m).contains("come from GitHub"));
    // Not even the integration may point a link somewhere else.
    let mut bad = c.link(c.issue, c.w.team);
    bad.source_id = git_source_id(c.w.ws, "acme/app", GIT_PULL_REQUEST, "8");
    bad.id = git_link_id(c.issue, bad.source_id);
    bad.url = "https://evil.test/acme/app/pull/8".into();
    assert!(nack(c.github(vec![c.insert(&bad)]).await).contains("github.com"));
    // A link belongs to the team of its issue.
    bad.url = "https://github.com/acme/app/pull/8".into();
    bad.team_id = c.other;
    assert!(nack(c.github(vec![c.insert(&bad)]).await).contains("team"));
}

async fn a_state_move_by_the_integration_is_attributed_and_notified(c: Ctx) {
    let f: Fields = [("state_id".to_string(), Value::Id(c.w.states[3]))].into();
    let op = Op::Update {
        model: ModelKind::Issue,
        id: c.issue,
        fields: f,
    };
    let actor = github_actor_id(c.w.ws);
    let id = Uuid::now_v7();
    let note = IssueHistory {
        id,
        team_id: c.w.team,
        issue_id: c.issue,
        actor_id: actor,
        field: GIT_HISTORY_FIELD.into(),
        from_value: Some("linked".into()),
        to_value: Some("pull request acme/app#7".into()),
        created_at: 1,
    };
    let entry = Op::Insert {
        model: ModelKind::IssueHistory,
        id,
        fields: note.to_fields(),
    };
    // The actor is no user: only the server may write in its name.
    let m =
        c.e.mutate(&user_ctx(c.w.ws, c.w.owner), tx(vec![entry.clone()]))
            .await
            .unwrap();
    nack(m);
    ack(c.github(vec![entry, op]).await);
    let history = c.rows(ModelKind::IssueHistory, c.issue).await;
    assert!(
        history
            .iter()
            .any(|h| h.str("field") == "state_id" && h.id_field("actor_id") == Some(actor))
    );
    let notices = c
        .store
        .by_index(c.w.ws, ModelKind::Notification, "user_id", c.bob)
        .await
        .unwrap();
    assert!(
        notices
            .iter()
            .any(|n| n.id_field("actor_id") == Some(actor))
    );
}

async fn links_go_with_their_issue_and_follow_a_team_move(c: Ctx) {
    let link = c.link(c.issue, c.w.team);
    ack(c.github(vec![c.insert(&link)]).await);
    // A move as the app does it: insert the copy, delete the original, in one transaction.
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
    ack(c
        .e
        .mutate(&user_ctx(c.w.ws, c.w.owner), tx(ops))
        .await
        .unwrap());
    assert!(c.rows(ModelKind::GitLink, c.issue).await.is_empty());
    let carried = c.rows(ModelKind::GitLink, moved).await;
    assert_eq!(carried.len(), 1);
    assert_eq!(carried[0].id, git_link_id(moved, link.source_id));
    assert_eq!(carried[0].groups, vec![c.other]);
    let delete = Op::Delete {
        model: ModelKind::Issue,
        id: moved,
    };
    ack(c
        .e
        .mutate(&user_ctx(c.w.ws, c.w.owner), tx(vec![delete]))
        .await
        .unwrap());
    assert!(c.rows(ModelKind::GitLink, moved).await.is_empty());
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    only_the_server_writes_links(setup(store()).await).await;
    a_state_move_by_the_integration_is_attributed_and_notified(setup(store()).await).await;
    links_go_with_their_issue_and_follow_a_team_move(setup(store()).await).await;
}

#[test]
fn git_links_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn git_links_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
