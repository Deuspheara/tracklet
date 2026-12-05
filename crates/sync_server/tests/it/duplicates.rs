//! Marking a duplicate moves its files to the original; undoing the mark, or deleting the
//! original, gives them back.
use bus::MemoryBus;
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

struct Ctx {
    e: Engine,
    store: MemStore,
    w: World,
}

impl Ctx {
    async fn new() -> Ctx {
        let store = MemStore::new();
        let e = Engine::new(
            Arc::new(store.clone()),
            Arc::new(MemoryBus::new()),
            Arc::new(ManualClock::default()),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        Ctx { e, store, w }
    }

    async fn run(&self, op: Op) {
        let r = self
            .e
            .mutate(&user_ctx(self.w.ws, self.w.owner), tx(vec![op]))
            .await
            .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
    }

    async fn issue(&self, team: Uuid, state: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        self.run(Op::Insert {
            model: ModelKind::Issue,
            id,
            fields: new_issue_fields(team, state, self.w.owner, "x", "a0"),
        })
        .await;
        id
    }

    async fn here(&self) -> Uuid {
        self.issue(self.w.team, self.w.states[1]).await
    }

    /// A file uploaded to `issue`.
    async fn file(&self, issue: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let row = Attachment {
            id,
            team_id: self.team_of(ModelKind::Issue, issue).await,
            issue_id: issue,
            filename: "a.png".into(),
            size: 1,
            content_type: "image/png".into(),
            s3_key: format!("{}{id}-a.png", attachment_key_prefix(self.w.ws, issue)),
            creator_id: self.w.owner,
            created_at: 0,
        };
        self.run(Op::Insert {
            model: ModelKind::Attachment,
            id,
            fields: row.to_fields(),
        })
        .await;
        id
    }

    async fn mark(&self, duplicate: Uuid, original: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let row = IssueRelation {
            id,
            team_id: self.team_of(ModelKind::Issue, duplicate).await,
            issue_id: duplicate,
            related_issue_id: original,
            kind: RELATION_DUPLICATE,
        };
        self.run(Op::Insert {
            model: ModelKind::IssueRelation,
            id,
            fields: row.to_fields(),
        })
        .await;
        id
    }

    async fn delete(&self, model: ModelKind, id: Uuid) {
        self.run(Op::Delete { model, id }).await;
    }

    async fn team_of(&self, model: ModelKind, id: Uuid) -> Uuid {
        let row = self.store.get(self.w.ws, model, id).await.unwrap();
        row.expect("row").id_field("team_id").unwrap()
    }

    /// The issue a file is listed under, `None` once deleted.
    async fn on(&self, file: Uuid) -> Option<Uuid> {
        self.store
            .get(self.w.ws, ModelKind::Attachment, file)
            .await
            .unwrap()
            .and_then(|r| r.id_field("issue_id"))
    }
}

#[test]
fn files_follow_the_original_and_come_back_when_the_mark_goes() {
    block_on(async {
        let c = Ctx::new().await;
        let (dup, original) = (c.here().await, c.here().await);
        let (theirs, own) = (c.file(dup).await, c.file(original).await);
        let mark = c.mark(dup, original).await;
        assert_eq!(c.on(theirs).await, Some(original));
        assert_eq!(c.on(own).await, Some(original));
        c.delete(ModelKind::IssueRelation, mark).await;
        assert_eq!(c.on(theirs).await, Some(dup));
        assert_eq!(c.on(own).await, Some(original), "its own files stay");
    });
}

#[test]
fn a_chain_of_duplicates_ends_on_the_last_original_and_unwinds_link_by_link() {
    block_on(async {
        let c = Ctx::new().await;
        let (a, b, last) = (c.here().await, c.here().await, c.here().await);
        let (from_a, from_b) = (c.file(a).await, c.file(b).await);
        let first = c.mark(a, b).await;
        let second = c.mark(b, last).await;
        assert_eq!(c.on(from_a).await, Some(last));
        assert_eq!(c.on(from_b).await, Some(last));
        c.delete(ModelKind::IssueRelation, first).await;
        assert_eq!(c.on(from_a).await, Some(a));
        assert_eq!(c.on(from_b).await, Some(last));
        c.delete(ModelKind::IssueRelation, second).await;
        assert_eq!(c.on(from_b).await, Some(b));
    });
}

#[test]
fn deleting_the_original_keeps_the_borrowed_files_and_a_cycle_does_not_hang() {
    block_on(async {
        let c = Ctx::new().await;
        let (dup, original) = (c.here().await, c.here().await);
        let (theirs, own) = (c.file(dup).await, c.file(original).await);
        c.mark(dup, original).await;
        c.delete(ModelKind::Issue, original).await;
        assert_eq!(c.on(theirs).await, Some(dup));
        assert_eq!(c.on(own).await, None);
        let (x, y) = (c.here().await, c.here().await);
        let file = c.file(x).await;
        c.mark(x, y).await;
        c.mark(y, x).await;
        assert!(c.on(file).await.is_some());
    });
}

#[test]
fn a_moved_duplicates_files_stay_with_the_original() {
    block_on(async {
        let c = Ctx::new().await;
        let (dup, original) = (c.here().await, c.here().await);
        let file = c.file(dup).await;
        let mark = c.mark(dup, original).await;
        // As the app moves it: the copy, the mark pointed at the copy, the original gone.
        let (moved, again) = (Uuid::now_v7(), Uuid::now_v7());
        let relation = IssueRelation {
            id: again,
            team_id: c.w.team,
            issue_id: moved,
            related_issue_id: original,
            kind: RELATION_DUPLICATE,
        };
        let other = Uuid::now_v7();
        let system = system_ctx(c.w.ws, c.w.owner);
        let team = default_team_ops(other, "Other", "OTH", 0, &[c.w.owner]);
        c.e.mutate(&system, tx(team)).await.unwrap();
        let state = Uuid::new_v5(&NS, format!("{other}/state/1").as_bytes());
        let ops = vec![
            Op::Insert {
                model: ModelKind::Issue,
                id: moved,
                fields: new_issue_fields(other, state, c.w.owner, "x", "a0"),
            },
            Op::Delete {
                model: ModelKind::IssueRelation,
                id: mark,
            },
            Op::Insert {
                model: ModelKind::IssueRelation,
                id: again,
                fields: IssueRelation {
                    team_id: other,
                    ..relation
                }
                .to_fields(),
            },
            Op::Delete {
                model: ModelKind::Issue,
                id: dup,
            },
        ];
        let r =
            c.e.mutate(&user_ctx(c.w.ws, c.w.owner), tx(ops))
                .await
                .unwrap();
        assert!(matches!(r, ServerMsg::Ack { .. }), "{r:?}");
        assert_eq!(c.on(file).await, Some(original));
    });
}

#[test]
fn a_file_moved_to_another_team_belongs_to_that_team() {
    block_on(async {
        let c = Ctx::new().await;
        let team = Uuid::now_v7();
        let ops = default_team_ops(team, "Other", "OTH", 0, &[c.w.owner]);
        c.e.mutate(&system_ctx(c.w.ws, c.w.owner), tx(ops))
            .await
            .unwrap();
        let state = Uuid::new_v5(&NS, format!("{team}/state/1").as_bytes());
        let (dup, original) = (c.here().await, c.issue(team, state).await);
        let file = c.file(dup).await;
        let last = c.store.last_sync_id(c.w.ws).await.unwrap();
        c.mark(dup, original).await;
        assert_eq!(c.team_of(ModelKind::Attachment, file).await, team);
        let actions = c.store.actions(c.w.ws, last, i64::MAX, 20).await.unwrap();
        let seen: Vec<_> = actions
            .iter()
            .filter(|a| a.model == ModelKind::Attachment)
            .map(|a| (a.action, a.groups.clone()))
            .collect();
        assert_eq!(
            seen,
            [
                (Action::Delete, vec![c.w.team]),
                (Action::Insert, vec![team])
            ]
        );
    });
}
