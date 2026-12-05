//! `IssueDescriptionVersion` (TRK-209): a version of an issue's description for each stretch of
//! somebody's edits, as markdown; what it said before the first edit kept; the latest 50 kept;
//! written by the server only, an admin alone may delete one; following its issue to another team
//! and going with it; never sent to a build from before it. On the memory and Postgres stores.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const MINUTE: i64 = 60_000;

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    clock: Arc<ManualClock>,
    w: World,
    member: Uuid,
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
    let clock = Arc::new(ManualClock::default());
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        clock.clone(),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let member = Uuid::now_v7();
    add_user(&e, &w, member, "Bot", ROLE_MEMBER, &[w.team]).await;
    let other = Uuid::now_v7();
    let ops = default_team_ops(other, "Other", "OTH", 0, &[w.owner, member]);
    ack(e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap());
    clock.0.store(1_000_000, Ordering::SeqCst);
    let issue = Uuid::now_v7();
    let mut f = new_issue_fields(w.team, w.states[1], w.owner, "Fix login", "a0");
    f.insert(
        "description".into(),
        Value::Bytes(markdown::from_markdown("Users cannot sign in.")),
    );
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
        clock,
        w,
        member,
        other,
        issue,
    }
}

impl Ctx {
    async fn as_user(&self, user: Uuid, ops: Vec<Op>) -> ServerMsg {
        self.e
            .mutate(&user_ctx(self.w.ws, user), tx(ops))
            .await
            .unwrap()
    }

    /// `user` makes the description of `issue` say `text`.
    async fn describe(&self, user: Uuid, issue: Uuid, text: &str) {
        let row = self
            .store
            .get(self.w.ws, ModelKind::Issue, issue)
            .await
            .unwrap()
            .expect("the issue");
        let cur = match row.get("description") {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        };
        let op = Op::LoroUpdate {
            model: ModelKind::Issue,
            id: issue,
            field: "description".into(),
            update: markdown::replace_markdown(&cur, text),
        };
        ack(self.as_user(user, vec![op]).await);
    }

    /// The versions of `issue`, oldest first, as (author, text).
    async fn versions(&self, issue: Uuid) -> Vec<Row> {
        let mut rows = self
            .store
            .by_index(
                self.w.ws,
                ModelKind::IssueDescriptionVersion,
                "issue_id",
                issue,
            )
            .await
            .unwrap();
        rows.sort_by_key(|r| (r.int("created_at"), r.id));
        rows
    }

    async fn texts(&self, issue: Uuid) -> Vec<(Uuid, String)> {
        self.versions(issue)
            .await
            .iter()
            .map(|r| (r.id_field("author_id").unwrap(), r.str("text").to_string()))
            .collect()
    }

    fn later(&self, minutes: i64) {
        self.clock.0.fetch_add(minutes * MINUTE, Ordering::SeqCst);
    }
}

async fn a_stretch_of_edits_is_one_version(c: Ctx) {
    let (owner, bot) = (c.w.owner, c.member);
    assert!(c.versions(c.issue).await.is_empty(), "never edited");
    // The first edit keeps what the issue said before, as its creator's.
    c.describe(bot, c.issue, "Users cannot sign in on Safari.")
        .await;
    c.later(3);
    c.describe(bot, c.issue, "Users cannot sign in on Safari 17.")
        .await;
    assert_eq!(
        c.texts(c.issue).await,
        vec![
            (owner, "Users cannot sign in.".to_string()),
            (bot, "Users cannot sign in on Safari 17.".to_string()),
        ]
    );
    let stretch = &c.versions(c.issue).await[1];
    assert!(stretch.int("updated_at") > stretch.int("created_at"));
    // After a pause, or by someone else, it is another version.
    c.later(11);
    c.describe(bot, c.issue, "Safari 17 only.").await;
    c.describe(owner, c.issue, "Safari 17 only, since 2.3.")
        .await;
    let texts: Vec<String> = c.texts(c.issue).await.into_iter().map(|t| t.1).collect();
    assert_eq!(
        texts,
        [
            "Users cannot sign in.",
            "Users cannot sign in on Safari 17.",
            "Safari 17 only.",
            "Safari 17 only, since 2.3.",
        ]
    );
    // The same markdown again is no change.
    c.later(11);
    c.describe(bot, c.issue, "Safari 17 only, since 2.3.").await;
    assert_eq!(c.versions(c.issue).await.len(), 4);

    // An issue made without a description starts at its first text.
    let blank = Uuid::now_v7();
    let f = new_issue_fields(c.w.team, c.w.states[1], owner, "Empty", "a1");
    let op = Op::Insert {
        model: ModelKind::Issue,
        id: blank,
        fields: f,
    };
    ack(c.as_user(owner, vec![op]).await);
    c.describe(bot, blank, "Now it says something.").await;
    c.later(2);
    c.describe(bot, blank, "Now it says more.").await;
    assert_eq!(
        c.texts(blank).await,
        vec![(bot, "Now it says more.".to_string())]
    );
}

async fn the_latest_fifty_are_kept(c: Ctx) {
    for n in 1..=55 {
        c.later(11);
        c.describe(c.member, c.issue, &format!("Version {n}")).await;
    }
    let texts: Vec<String> = c.texts(c.issue).await.into_iter().map(|t| t.1).collect();
    assert_eq!(texts.len(), DESCRIPTION_VERSIONS_KEPT);
    assert_eq!(texts[0], "Version 6", "the oldest went first");
    assert_eq!(texts[49], "Version 55");
}

async fn only_the_server_writes_them_and_only_an_admin_deletes_one(c: Ctx) {
    c.describe(c.member, c.issue, "Token: hunter2").await;
    let versions = c.versions(c.issue).await;
    let leaked = versions.last().unwrap().clone();
    // No client writes one, nor changes one.
    let id = Uuid::now_v7();
    let forged = IssueDescriptionVersion {
        id,
        team_id: c.w.team,
        issue_id: c.issue,
        author_id: c.member,
        text: "Never said".into(),
        created_at: 1,
        updated_at: 1,
    };
    let op = Op::Insert {
        model: ModelKind::IssueDescriptionVersion,
        id,
        fields: forged.to_fields(),
    };
    assert!(nack(c.as_user(c.w.owner, vec![op]).await).contains("server-generated"));
    let edit = Op::Update {
        model: ModelKind::IssueDescriptionVersion,
        id: leaked.id,
        fields: [("text".to_string(), Value::Str("Token: ***".into()))].into(),
    };
    nack(c.as_user(c.w.owner, vec![edit]).await);
    // A member may not delete one; an admin may.
    let gone = || Op::Delete {
        model: ModelKind::IssueDescriptionVersion,
        id: leaked.id,
    };
    assert!(nack(c.as_user(c.member, vec![gone()]).await).contains("only an admin"));
    assert_eq!(c.versions(c.issue).await.len(), 2);
    ack(c.as_user(c.w.owner, vec![gone()]).await);
    let left: Vec<String> = c.texts(c.issue).await.into_iter().map(|t| t.1).collect();
    assert_eq!(left, ["Users cannot sign in."]);
}

async fn they_follow_their_issue_and_go_with_it(c: Ctx) {
    c.describe(c.member, c.issue, "Safari only.").await;
    let moved = Uuid::now_v7();
    let state = Uuid::new_v5(&NS, format!("{}/state/1", c.other).as_bytes());
    let mut f = new_issue_fields(c.other, state, c.w.owner, "Fix login", "a0");
    let row = c
        .store
        .get(c.w.ws, ModelKind::Issue, c.issue)
        .await
        .unwrap()
        .unwrap();
    f.insert(
        "description".into(),
        row.get("description").cloned().unwrap(),
    );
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
    let carried = c.versions(moved).await;
    assert_eq!(carried.len(), 2);
    assert!(
        carried
            .iter()
            .all(|r| r.groups == vec![c.other] && r.id_field("team_id") == Some(c.other))
    );
    assert!(c.versions(c.issue).await.is_empty());
    let delete = Op::Delete {
        model: ModelKind::Issue,
        id: moved,
    };
    ack(c.as_user(c.w.owner, vec![delete]).await);
    assert!(c.versions(moved).await.is_empty());
}

/// Every kind of row a session of `hash` is sent from `start` on.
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
    c.describe(c.member, c.issue, "Safari only.").await;
    let before = ALL_METAS
        .iter()
        .position(|m| m.kind == ModelKind::IssueDescriptionVersion)
        .expect("registered");
    let hash = compute_schema_hash(&ALL_METAS[..before]);
    let previous = ClientSchema::of_hash(hash).expect("still served");
    assert!(
        previous.knows(ModelKind::IssueWorkspace)
            && !previous.knows(ModelKind::IssueDescriptionVersion)
    );
    let old = sent(&c, hash, start).await;
    assert!(old.contains(&ModelKind::Issue));
    assert!(!old.contains(&ModelKind::IssueDescriptionVersion));
    assert!(
        sent(&c, SCHEMA_HASH, start)
            .await
            .contains(&ModelKind::IssueDescriptionVersion)
    );
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    a_stretch_of_edits_is_one_version(setup(store()).await).await;
    the_latest_fifty_are_kept(setup(store()).await).await;
    only_the_server_writes_them_and_only_an_admin_deletes_one(setup(store()).await).await;
    they_follow_their_issue_and_go_with_it(setup(store()).await).await;
    an_older_build_keeps_syncing_and_is_sent_none_of_them(setup(store()).await).await;
}

#[test]
fn description_versions_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn description_versions_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
