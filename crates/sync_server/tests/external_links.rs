//! `ExternalLink` (ADR 0031): only the server writes one, as a connector's actor; it follows its
//! issue when the issue moves team and goes with it; and a build from before it (the released Mac
//! app) keeps syncing and is sent none of it, nor the activity about it.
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

/// The schema of the builds before `ExternalLink` (Mac 0.2.0-beta.1).
const BEFORE_EXTERNAL_LINKS: u64 = 0x1461_8f9e_70db_0bb9;

struct Ctx {
    e: Arc<Engine>,
    store: Arc<dyn Store>,
    w: World,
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
    let other = Uuid::now_v7();
    let ops = default_team_ops(other, "Other", "OTH", 0, &[w.owner]);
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
        other,
        issue,
    }
}

impl Ctx {
    fn link(&self, issue: Uuid, team: Uuid) -> ExternalLink {
        let source = external_source_id(self.w.ws, "gitlab", "acme/app", GIT_PULL_REQUEST, "7");
        ExternalLink {
            id: external_link_id(issue, source),
            team_id: team,
            issue_id: issue,
            source_id: source,
            provider: "gitlab".into(),
            kind: GIT_PULL_REQUEST,
            repo: "acme/app".into(),
            number: 7,
            reference: "fix".into(),
            title: "Fix login".into(),
            url: "https://gitlab.com/acme/app/-/merge_requests/7".into(),
            state: GIT_OPEN,
            closing: true,
            created_at: 1,
            source_updated_at: 1,
        }
    }

    fn insert(&self, l: &ExternalLink) -> Op {
        Op::Insert {
            model: ModelKind::ExternalLink,
            id: l.id,
            fields: l.to_fields(),
        }
    }

    fn history(&self) -> Op {
        let id = Uuid::now_v7();
        Op::Insert {
            model: ModelKind::IssueHistory,
            id,
            fields: IssueHistory {
                id,
                team_id: self.w.team,
                issue_id: self.issue,
                actor_id: connector_actor_id(self.w.ws, "gitlab"),
                field: EXTERNAL_HISTORY_FIELD.into(),
                from_value: Some("linked".into()),
                to_value: Some("merge request acme/app!7".into()),
                created_at: 1,
            }
            .to_fields(),
        }
    }

    /// As GitLab's connector writes.
    async fn gitlab(&self, ops: Vec<Op>) -> ServerMsg {
        let ctx = system_ctx(self.w.ws, connector_actor_id(self.w.ws, "gitlab"));
        self.e.mutate(&ctx, tx(ops)).await.unwrap()
    }

    async fn rows(&self, model: ModelKind, issue: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, model, "issue_id", issue)
            .await
            .unwrap()
    }
}

async fn only_the_server_writes_them(c: Ctx) {
    let link = c.link(c.issue, c.w.team);
    let m =
        c.e.mutate(&user_ctx(c.w.ws, c.w.owner), tx(vec![c.insert(&link)]))
            .await
            .unwrap();
    assert!(nack(m).contains("connector"));
    // Nor activity in the connector's name.
    let m =
        c.e.mutate(&user_ctx(c.w.ws, c.w.owner), tx(vec![c.history()]))
            .await
            .unwrap();
    nack(m);
    ack(c.gitlab(vec![c.insert(&link), c.history()]).await);
    let mut bad = c.link(c.issue, c.w.team);
    bad.url = "http://gitlab.com/acme/app".into();
    bad.source_id = external_source_id(c.w.ws, "gitlab", "acme/app", GIT_PULL_REQUEST, "8");
    bad.id = external_link_id(c.issue, bad.source_id);
    assert!(nack(c.gitlab(vec![c.insert(&bad)]).await).contains("https"));
}

async fn they_follow_their_issue(c: Ctx) {
    let link = c.link(c.issue, c.w.team);
    ack(c.gitlab(vec![c.insert(&link)]).await);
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
    let carried = c.rows(ModelKind::ExternalLink, moved).await;
    assert_eq!(carried.len(), 1);
    assert_eq!(carried[0].id, external_link_id(moved, link.source_id));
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
    assert!(c.rows(ModelKind::ExternalLink, moved).await.is_empty());
}

/// Every row and action a session of `hash` is sent from `start` on.
async fn sent(c: &Ctx, hash: u64, start: i64) -> Vec<(ModelKind, Fields)> {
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
        .map(|a| (a.model, a.data))
        .collect()
}

async fn an_older_build_keeps_syncing_and_is_sent_none_of_them(c: Ctx) {
    let start = c.store.last_sync_id(c.w.ws).await.unwrap();
    let link = c.link(c.issue, c.w.team);
    let moved: Fields = [("state_id".to_string(), Value::Id(c.w.states[2]))].into();
    let update = Op::Update {
        model: ModelKind::Issue,
        id: c.issue,
        fields: moved,
    };
    ack(c.gitlab(vec![c.insert(&link), c.history(), update]).await);
    let previous = ClientSchema::of_hash(BEFORE_EXTERNAL_LINKS).expect("still served");
    assert!(previous.knows(ModelKind::GitLink) && !previous.knows(ModelKind::ExternalLink));
    let external = |(model, fields): &(ModelKind, Fields)| {
        *model == ModelKind::ExternalLink
            || fields.get("field").and_then(Value::as_str) == Some(EXTERNAL_HISTORY_FIELD)
    };
    let old = sent(&c, BEFORE_EXTERNAL_LINKS, start).await;
    assert!(!old.iter().any(external), "{old:?}");
    // It still hears that the issue moved.
    assert!(old.iter().any(|(m, _)| *m == ModelKind::Issue), "{old:?}");
    let new = sent(&c, SCHEMA_HASH, start).await;
    assert!(
        new.iter().any(|(m, _)| *m == ModelKind::ExternalLink),
        "{new:?}"
    );
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    only_the_server_writes_them(setup(store()).await).await;
    they_follow_their_issue(setup(store()).await).await;
    an_older_build_keeps_syncing_and_is_sent_none_of_them(setup(store()).await).await;
}

#[test]
fn external_links_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn external_links_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
