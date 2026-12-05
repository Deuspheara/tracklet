//! `IssueActivity`: the server records when an issue last changed and since when it holds its
//! status; text edits are coalesced, clients cannot write it, and issues that predate it get one.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

const DAY: i64 = 86_400_000;

struct Ctx {
    e: Engine,
    store: MemStore,
    clock: Arc<ManualClock>,
    w: World,
    issue: Uuid,
}

impl Ctx {
    async fn new() -> Ctx {
        let store = MemStore::new();
        let clock = Arc::new(ManualClock(DAY.into()));
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            clock.clone(),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let issue = Uuid::now_v7();
        let mut fields = new_issue_fields(w.team, w.states[1], w.owner, "x", "a0");
        fields.insert("created_at".into(), Value::Int(1000));
        let c = Ctx {
            e,
            store,
            clock,
            w,
            issue,
        };
        c.run(Op::Insert {
            model: ModelKind::Issue,
            id: issue,
            fields,
        })
        .await;
        c
    }

    async fn run(&self, op: Op) {
        let r = self
            .e
            .mutate(&user_ctx(self.w.ws, self.w.owner), tx(vec![op]))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }

    async fn set(&self, field: &str, value: Value) {
        let mut fields = Fields::new();
        fields.insert(field.into(), value);
        self.run(Op::Update {
            model: ModelKind::Issue,
            id: self.issue,
            fields,
        })
        .await;
    }

    async fn row(&self) -> Option<Row> {
        self.store
            .get(
                self.w.ws,
                ModelKind::IssueActivity,
                issue_activity_id(self.issue),
            )
            .await
            .unwrap()
    }

    /// `(updated_at, state_since)`.
    async fn times(&self) -> (i64, i64) {
        let r = self.row().await.expect("activity row");
        assert_eq!(r.id_field("issue_id"), Some(self.issue));
        (r.int("updated_at"), r.int("state_since"))
    }

    fn later(&self, ms: i64) -> i64 {
        self.clock.0.fetch_add(ms, Ordering::SeqCst) + ms
    }

    async fn describe(&self, text: &str) {
        self.run(Op::LoroUpdate {
            model: ModelKind::Issue,
            id: self.issue,
            field: "description".into(),
            update: richtext::from_plain(text),
        })
        .await;
    }
}

#[test]
fn changes_move_the_update_time_and_only_status_changes_restart_the_status_time() {
    block_on(async {
        let c = Ctx::new().await;
        assert!(
            c.row().await.is_none(),
            "a new issue counts from its creation"
        );
        let t = c.later(DAY);
        c.set("sort_key", Value::Str("b0".into())).await;
        assert!(c.row().await.is_none(), "reordering is not a change");
        c.set("priority", Value::Int(1)).await;
        let (updated, since) = c.times().await;
        assert!(updated >= t);
        assert_eq!(since, 1000);
        let t = c.later(DAY);
        c.set("state_id", Value::Id(c.w.states[2])).await;
        let (updated, since) = c.times().await;
        assert!(updated >= t && since == updated);
        let t = c.later(DAY);
        let comment = Uuid::now_v7();
        c.run(Op::Insert {
            model: ModelKind::Comment,
            id: comment,
            fields: Comment {
                id: comment,
                team_id: c.w.team,
                issue_id: c.issue,
                author_id: c.w.owner,
                body: LoroBytes(richtext::from_plain("hi")),
                parent_id: None,
                created_at: t,
            }
            .to_fields(),
        })
        .await;
        let (commented, kept) = c.times().await;
        assert!(commented >= t);
        assert_eq!(kept, since);
        let t = c.later(DAY);
        c.run(Op::Delete {
            model: ModelKind::Comment,
            id: comment,
        })
        .await;
        assert!(c.times().await.0 >= t);
        let t = c.later(DAY);
        c.run(Op::Archive {
            model: ModelKind::Issue,
            id: c.issue,
        })
        .await;
        assert!(c.times().await.0 >= t);
        c.run(Op::Delete {
            model: ModelKind::Issue,
            id: c.issue,
        })
        .await;
        assert!(c.row().await.is_none(), "goes with its issue");
    });
}

#[test]
fn typing_moves_the_time_at_most_once_a_minute_and_maintenance_never() {
    block_on(async {
        let c = Ctx::new().await;
        let t = c.later(DAY);
        c.describe("a").await;
        let first = c.times().await.0;
        assert!(first >= t);
        let before = c.store.last_sync_id(c.w.ws).await.unwrap();
        c.later(1_000);
        c.describe("ab").await;
        assert_eq!(c.times().await.0, first);
        // The text and the version of the description it extends (TRK-209); the activity time
        // is not logged again.
        assert_eq!(
            c.store.last_sync_id(c.w.ws).await.unwrap(),
            before + 2,
            "only the text itself and its version are logged"
        );
        let t = c.later(60_000);
        c.describe("abc").await;
        let second = c.times().await.0;
        assert!(second >= t);
        c.later(DAY);
        let r =
            c.e.mutate(
                &system_ctx(c.w.ws, c.w.owner),
                tx(vec![Op::LoroUpdate {
                    model: ModelKind::Issue,
                    id: c.issue,
                    field: "description".into(),
                    update: richtext::from_plain("reformatted"),
                }]),
            )
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        assert_eq!(c.times().await.0, second);
    });
}

#[test]
fn clients_cannot_write_it() {
    block_on(async {
        let c = Ctx::new().await;
        c.set("priority", Value::Int(1)).await;
        let mut fields = Fields::new();
        fields.insert("updated_at".into(), Value::Int(0));
        let r =
            c.e.mutate(
                &user_ctx(c.w.ws, c.w.owner),
                tx(vec![Op::Update {
                    model: ModelKind::IssueActivity,
                    id: issue_activity_id(c.issue),
                    fields,
                }]),
            )
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Nack { .. }), "{r:?}");
    });
}

#[test]
fn issues_that_predate_it_get_their_times_from_history_once() {
    block_on(async {
        let c = Ctx::new().await;
        c.later(DAY);
        c.set("state_id", Value::Id(c.w.states[2])).await;
        let moved = c.times().await.1;
        c.later(DAY);
        c.set("priority", Value::Int(2)).await;
        let changed = c.times().await.0;
        // As a database from before activity rows looks.
        let mut st = c.store.begin(c.w.ws).await.unwrap();
        st.lock().await.unwrap();
        st.remove(ModelKind::IssueActivity, issue_activity_id(c.issue))
            .await
            .unwrap();
        st.commit().await.unwrap();
        let last = c.store.last_sync_id(c.w.ws).await.unwrap();
        assert_eq!(c.e.backfill_activity(c.w.ws).await.unwrap(), 1);
        assert_eq!(c.times().await, (changed, moved));
        let logged = c.store.actions(c.w.ws, last, i64::MAX, 10).await.unwrap();
        assert_eq!(logged.len(), 1, "clients are told");
        assert_eq!(logged[0].model, ModelKind::IssueActivity);
        assert_eq!(c.e.backfill_activity(c.w.ws).await.unwrap(), 0);
    });
}
