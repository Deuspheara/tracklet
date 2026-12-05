//! `IssueSubscription` (TRK-194): a person follows or mutes an issue for themselves only; the
//! choice is private, follows its issue to another team and goes with it or with its person; and
//! it decides who hears of comments and status changes, never of assignments or mentions. A build
//! from before it keeps syncing and is sent none. Scenarios run on the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

/// `Notification.kind` of a comment, a status change and an assignment (`engine::NOTIF_*`).
const COMMENTED: i64 = 3;
const STATUS: i64 = 2;
const ASSIGNED: i64 = 0;

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
    /// Members of the team, and a guest of it.
    member: Uuid,
    second: Uuid,
    guest: Uuid,
    other: Uuid,
    /// Made by the owner, assigned to nobody.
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
    let (member, second, guest) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    add_user(&e, &w, member, "Bot", ROLE_MEMBER, &[w.team]).await;
    add_user(&e, &w, second, "Grace", ROLE_MEMBER, &[w.team]).await;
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
        second,
        guest,
        other,
        issue,
    }
}

impl Ctx {
    fn choice(&self, user: Uuid, issue: Uuid, subscribed: bool) -> Op {
        let id = issue_subscription_id(user, issue);
        Op::Insert {
            model: ModelKind::IssueSubscription,
            id,
            fields: IssueSubscription {
                id,
                user_id: user,
                issue_id: issue,
                subscribed,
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

    async fn choices(&self, issue: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, ModelKind::IssueSubscription, "issue_id", issue)
            .await
            .unwrap()
    }

    /// The kinds of the notifications `user` has about the issue.
    async fn heard(&self, user: Uuid) -> Vec<i64> {
        let mut kinds: Vec<i64> = self
            .store
            .by_index(self.w.ws, ModelKind::Notification, "user_id", user)
            .await
            .unwrap()
            .iter()
            .filter(|n| n.id_field("issue_id") == Some(self.issue))
            .map(|n| n.int("kind"))
            .collect();
        kinds.sort_unstable();
        kinds
    }

    async fn comment(&self, by: Uuid) {
        let id = Uuid::now_v7();
        let op = Op::Insert {
            model: ModelKind::Comment,
            id,
            fields: Comment {
                id,
                team_id: self.w.team,
                issue_id: self.issue,
                author_id: by,
                body: LoroBytes(richtext::from_plain("hi")),
                parent_id: None,
                created_at: 2,
            }
            .to_fields(),
        };
        ack(self.as_user(by, vec![op]).await);
    }

    async fn set(&self, by: Uuid, field: &str, value: Value) {
        let op = Op::Update {
            model: ModelKind::Issue,
            id: self.issue,
            fields: [(field.to_string(), value)].into(),
        };
        ack(self.as_user(by, vec![op]).await);
    }
}

async fn only_ones_own_and_only_to_read(c: Ctx) {
    let issue = c.issue;
    // Not in another's name.
    let theirs = c.choice(c.w.owner, issue, true);
    nack(c.as_user(c.member, vec![theirs]).await);
    // Not with an id of something else.
    let mut wrong = c.choice(c.member, issue, true);
    if let Op::Insert { id, .. } = &mut wrong {
        *id = Uuid::now_v7();
    }
    assert!(nack(c.as_user(c.member, vec![wrong]).await).contains("derive"));
    // A guest follows, as they may comment.
    ack(c
        .as_user(c.guest, vec![c.choice(c.guest, issue, true)])
        .await);
    ack(c
        .as_user(c.member, vec![c.choice(c.member, issue, true)])
        .await);
    // Made again, it is not a clash and keeps what it says: a choice made first (on another
    // device) wins over an old one uploaded later. A change of mind is an update.
    ack(c
        .as_user(c.member, vec![c.choice(c.member, issue, false)])
        .await);
    let id = issue_subscription_id(c.member, issue);
    let said = || async {
        let row = c
            .store
            .get(c.w.ws, ModelKind::IssueSubscription, id)
            .await
            .unwrap();
        row.unwrap().get("subscribed").cloned()
    };
    assert_eq!(said().await, Some(Value::Bool(true)));
    let off = Op::Update {
        model: ModelKind::IssueSubscription,
        id,
        fields: [("subscribed".to_string(), Value::Bool(false))].into(),
    };
    ack(c.as_user(c.member, vec![off]).await);
    assert_eq!(said().await, Some(Value::Bool(false)));
    // Not handed over nor moved to another issue.
    for (field, value) in [("user_id", c.second), ("issue_id", Uuid::now_v7())] {
        let op = Op::Update {
            model: ModelKind::IssueSubscription,
            id,
            fields: [(field.to_string(), Value::Id(value))].into(),
        };
        nack(c.as_user(c.member, vec![op]).await);
    }
    // Nobody else changes or removes it.
    let gone = || Op::Delete {
        model: ModelKind::IssueSubscription,
        id,
    };
    nack(c.as_user(c.second, vec![gone()]).await);
    ack(c.as_user(c.member, vec![gone()]).await);
    // An issue of a team one is not in is not there to follow.
    let hidden = Uuid::now_v7();
    let state = Uuid::new_v5(&NS, format!("{}/state/1", c.other).as_bytes());
    let f = new_issue_fields(c.other, state, c.w.owner, "Elsewhere", "a0");
    let op = Op::Insert {
        model: ModelKind::Issue,
        id: hidden,
        fields: f,
    };
    ack(c.as_user(c.w.owner, vec![op]).await);
    nack(
        c.as_user(c.second, vec![c.choice(c.second, hidden, true)])
            .await,
    );
    // Private: the row lives in its person's group alone.
    let groups = c.choices(issue).await.into_iter().map(|r| r.groups);
    assert!(groups.into_iter().all(|g| g == vec![c.guest]));
}

async fn subscribers_hear_and_the_muted_do_not(c: Ctx) {
    // The member follows; the owner made it and mutes it.
    ack(c
        .as_user(c.member, vec![c.choice(c.member, c.issue, true)])
        .await);
    ack(c
        .as_user(c.w.owner, vec![c.choice(c.w.owner, c.issue, false)])
        .await);
    c.comment(c.second).await;
    assert_eq!(c.heard(c.member).await, vec![COMMENTED]);
    assert!(c.heard(c.w.owner).await.is_empty());
    c.set(c.second, "state_id", Value::Id(c.w.states[2])).await;
    assert_eq!(c.heard(c.member).await, vec![STATUS, COMMENTED]);
    assert!(c.heard(c.w.owner).await.is_empty());
    // Speaking in it alone does not make one hear more (Quentin, 2026-12-05).
    c.comment(c.member).await;
    c.set(c.member, "state_id", Value::Id(c.w.states[1])).await;
    assert!(c.heard(c.second).await.is_empty());
    // Nobody hears of their own doing.
    assert_eq!(c.heard(c.member).await, vec![STATUS, COMMENTED]);
    // An assignment reaches even someone who muted the issue.
    ack(c
        .as_user(c.second, vec![c.choice(c.second, c.issue, false)])
        .await);
    c.set(c.member, "assignee_id", Value::Id(c.second)).await;
    assert_eq!(c.heard(c.second).await, vec![ASSIGNED]);
    // Muted, the assignee hears no comment; unmuted (the row gone), they do again.
    c.comment(c.member).await;
    assert_eq!(c.heard(c.second).await, vec![ASSIGNED]);
    let unmute = Op::Delete {
        model: ModelKind::IssueSubscription,
        id: issue_subscription_id(c.second, c.issue),
    };
    ack(c.as_user(c.second, vec![unmute]).await);
    c.comment(c.member).await;
    assert_eq!(c.heard(c.second).await, vec![ASSIGNED, COMMENTED]);
}

async fn they_follow_their_issue_and_go_with_it(c: Ctx) {
    ack(c
        .as_user(c.member, vec![c.choice(c.member, c.issue, true)])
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
    let carried = c.choices(moved).await;
    assert_eq!(carried.len(), 1);
    assert_eq!(carried[0].id, issue_subscription_id(c.member, moved));
    assert_eq!(carried[0].get("subscribed"), Some(&Value::Bool(true)));
    assert_eq!(carried[0].groups, vec![c.member]);
    let delete = Op::Delete {
        model: ModelKind::Issue,
        id: moved,
    };
    ack(c.as_user(c.w.owner, vec![delete]).await);
    assert!(c.choices(moved).await.is_empty());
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
        .as_user(c.w.owner, vec![c.choice(c.w.owner, c.issue, true)])
        .await);
    let before = ALL_METAS
        .iter()
        .position(|m| m.kind == ModelKind::IssueSubscription)
        .expect("registered");
    let hash = compute_schema_hash(&ALL_METAS[..before]);
    let previous = ClientSchema::of_hash(hash).expect("still served");
    assert!(!previous.knows(ModelKind::IssueSubscription));
    assert!(
        !sent(&c, hash, start)
            .await
            .contains(&ModelKind::IssueSubscription)
    );
    assert!(
        sent(&c, SCHEMA_HASH, start)
            .await
            .contains(&ModelKind::IssueSubscription)
    );
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    only_ones_own_and_only_to_read(setup(store()).await).await;
    subscribers_hear_and_the_muted_do_not(setup(store()).await).await;
    they_follow_their_issue_and_go_with_it(setup(store()).await).await;
    an_older_build_keeps_syncing_and_is_sent_none_of_them(setup(store()).await).await;
}

#[test]
fn issue_subscriptions_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn issue_subscriptions_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
