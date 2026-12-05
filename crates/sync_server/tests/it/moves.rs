//! A move to another team (delete an issue, insert its copy, one transaction) keeps what hangs
//! off it, and so does undoing it. Scenarios run on the memory and Postgres stores.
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
    /// The team the issue moves to; `owner` is its only member.
    other: Uuid,
    /// A member of the first team only.
    bob: Uuid,
    issue: Uuid,
    project: Uuid,
}

/// Everything hung off the issue.
struct Hung {
    comment: Uuid,
    reply: Uuid,
    file: Uuid,
    history: Uuid,
    milestone: Uuid,
}

fn insert<E: Entity>(model: ModelKind, e: &E) -> Op {
    let fields = e.to_fields();
    let id = fields.get("id").and_then(Value::as_id).expect("an id");
    Op::Insert { model, id, fields }
}

fn delete(model: ModelKind, id: Uuid) -> Op {
    Op::Delete { model, id }
}

/// `by_bob`: who files the issue, else the owner.
async fn setup(store: Arc<dyn Store>, by_bob: bool) -> Ctx {
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(MemoryBus::new()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let bob = Uuid::now_v7();
    add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[w.team]).await;
    let c = Ctx {
        e,
        store,
        other: Uuid::now_v7(),
        bob,
        issue: Uuid::now_v7(),
        project: Uuid::now_v7(),
        w,
    };
    let ops = default_team_ops(c.other, "Other", "OTH", 0, &[c.w.owner]);
    c.send(system_ctx(c.w.ws, c.w.owner), ops).await;
    let project = Project {
        id: c.project,
        name: "Ship".into(),
        summary: String::new(),
        state: 0,
        lead_id: None,
        start_date: None,
        target_date: None,
        color: "#888888".into(),
        archived_at: None,
    };
    c.as_user(c.w.owner, vec![insert(ModelKind::Project, &project)])
        .await;
    let creator = if by_bob { c.bob } else { c.w.owner };
    let mut f = new_issue_fields(c.w.team, c.w.states[1], creator, "Fix login", "a0");
    f.insert("project_id".into(), Value::Id(c.project));
    let op = Op::Insert {
        model: ModelKind::Issue,
        id: c.issue,
        fields: f,
    };
    c.as_user(creator, vec![op]).await;
    c
}

impl Ctx {
    async fn send(&self, who: AuthCtx, ops: Vec<Op>) {
        let m = self.e.mutate(&who, tx(ops)).await.unwrap();
        assert!(matches!(m, ServerMsg::Ack { .. }), "{m:?}");
    }

    async fn as_user(&self, user: Uuid, ops: Vec<Op>) {
        self.send(user_ctx(self.w.ws, user), ops).await;
    }

    async fn row(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }

    async fn on(&self, model: ModelKind, issue: Uuid) -> Vec<Row> {
        self.store
            .by_index(self.w.ws, model, "issue_id", issue)
            .await
            .unwrap()
    }

    fn comment(&self, id: Uuid, author: Uuid, parent: Option<Uuid>) -> Op {
        let row = Comment {
            id,
            team_id: self.w.team,
            issue_id: self.issue,
            author_id: author,
            body: LoroBytes(richtext::from_plain("What was said")),
            parent_id: parent,
            created_at: 5,
        };
        insert(ModelKind::Comment, &row)
    }

    fn reaction(&self, user: Uuid, comment: Option<Uuid>) -> Op {
        let row = Reaction {
            id: reaction_id(user, self.issue, comment, "👍"),
            team_id: self.w.team,
            issue_id: self.issue,
            comment_id: comment,
            user_id: user,
            emoji: "👍".into(),
            created_at: 6,
        };
        insert(ModelKind::Reaction, &row)
    }

    async fn hang(&self) -> Hung {
        let mut h = Hung {
            comment: Uuid::now_v7(),
            reply: Uuid::now_v7(),
            file: Uuid::now_v7(),
            history: Uuid::nil(),
            milestone: Uuid::now_v7(),
        };
        let (owner, bob) = (self.w.owner, self.bob);
        self.as_user(bob, vec![self.comment(h.comment, bob, None)])
            .await;
        self.as_user(owner, vec![self.comment(h.reply, owner, Some(h.comment))])
            .await;
        self.as_user(bob, vec![self.reaction(bob, None)]).await;
        self.as_user(owner, vec![self.reaction(owner, Some(h.comment))])
            .await;
        let file = Attachment {
            id: h.file,
            team_id: self.w.team,
            issue_id: self.issue,
            filename: "a.png".into(),
            size: 1,
            content_type: "image/png".into(),
            s3_key: format!(
                "{}{}-a.png",
                attachment_key_prefix(self.w.ws, self.issue),
                h.file
            ),
            creator_id: bob,
            created_at: 7,
        };
        self.as_user(bob, vec![insert(ModelKind::Attachment, &file)])
            .await;
        // The server writes the history of a change.
        let priority: Fields = [("priority".to_string(), Value::Int(1))].into();
        let change = Op::Update {
            model: ModelKind::Issue,
            id: self.issue,
            fields: priority,
        };
        self.as_user(bob, vec![change]).await;
        h.history = self.on(ModelKind::IssueHistory, self.issue).await[0].id;
        let milestone = Milestone {
            id: h.milestone,
            project_id: self.project,
            name: "Beta".into(),
            description: None,
            target_date: None,
            sort_key: "a0".into(),
            completed_at: None,
        };
        let on_it = IssueMilestone {
            id: issue_milestone_id(self.issue),
            team_id: self.w.team,
            issue_id: self.issue,
            milestone_id: Some(h.milestone),
        };
        self.as_user(
            owner,
            vec![
                insert(ModelKind::Milestone, &milestone),
                insert(ModelKind::IssueMilestone, &on_it),
            ],
        )
        .await;
        // The owner reads both teams; bob only the first.
        for user in [owner, bob] {
            let reminder = Reminder {
                id: reminder_id(user, self.issue),
                user_id: user,
                issue_id: self.issue,
                due_at: i64::MAX,
                queue_id: self.w.ws,
                created_at: 9,
            };
            self.as_user(user, vec![insert(ModelKind::Reminder, &reminder)])
                .await;
        }
        h
    }

    /// The copy of `from` in the other team, as the app builds it.
    async fn copy(&self, from: Uuid, to: Uuid) -> Op {
        let mut fields = self.row(ModelKind::Issue, from).await.unwrap().fields;
        let state = Uuid::new_v5(&NS, format!("{}/state/1", self.other).as_bytes());
        fields.insert("id".into(), Value::Id(to));
        fields.insert("team_id".into(), Value::Id(self.other));
        fields.insert("state_id".into(), Value::Id(state));
        fields.insert("creator_id".into(), Value::Id(self.w.owner));
        fields.insert("created_at".into(), Value::Int(1_000));
        Op::Insert {
            model: ModelKind::Issue,
            id: to,
            fields,
        }
    }

    /// Everything of `Hung` is on `issue` of `team`.
    async fn holds(&self, h: &Hung, issue: Uuid, team: Uuid) {
        for (model, id) in [
            (ModelKind::Comment, h.comment),
            (ModelKind::Comment, h.reply),
            (ModelKind::Attachment, h.file),
            (ModelKind::IssueHistory, h.history),
            (ModelKind::IssueMilestone, issue_milestone_id(issue)),
            (
                ModelKind::Reaction,
                reaction_id(self.bob, issue, None, "👍"),
            ),
            (
                ModelKind::Reaction,
                reaction_id(self.w.owner, issue, Some(h.comment), "👍"),
            ),
            (ModelKind::Reminder, reminder_id(self.w.owner, issue)),
        ] {
            let row = self
                .row(model, id)
                .await
                .unwrap_or_else(|| panic!("{} was lost", model.name()));
            assert_eq!(row.id_field("issue_id"), Some(issue), "{}", model.name());
            if model != ModelKind::Reminder {
                assert_eq!(row.groups, vec![team], "{}", model.name());
                assert_eq!(row.id_field("team_id"), Some(team), "{}", model.name());
            }
        }
        let reply = self.row(ModelKind::Comment, h.reply).await.unwrap();
        assert_eq!(reply.id_field("parent_id"), Some(h.comment));
        let said = match reply.get("body") {
            Some(Value::Bytes(b)) => richtext::to_plain(b),
            _ => String::new(),
        };
        assert_eq!(said, "What was said");
    }
}

async fn a_move_keeps_everything_and_so_does_undoing_it(c: Ctx) {
    let h = c.hang().await;
    let before = c.row(ModelKind::Issue, c.issue).await.unwrap();
    let moved = Uuid::now_v7();
    let copy = c.copy(c.issue, moved).await;
    c.as_user(c.w.owner, vec![copy, delete(ModelKind::Issue, c.issue)])
        .await;

    c.holds(&h, moved, c.other).await;
    for model in [
        ModelKind::Comment,
        ModelKind::Attachment,
        ModelKind::IssueHistory,
        ModelKind::Reaction,
        ModelKind::Reminder,
    ] {
        assert!(c.on(model, c.issue).await.is_empty(), "{}", model.name());
    }
    // Bob cannot read the other team: no reminder about it.
    let reminder = reminder_id(c.bob, moved);
    assert!(c.row(ModelKind::Reminder, reminder).await.is_none());

    // Undo, as the app sends it: the original comes back and the copy goes.
    let back = Op::Insert {
        model: ModelKind::Issue,
        id: c.issue,
        fields: before.fields.clone(),
    };
    c.as_user(c.w.owner, vec![back, delete(ModelKind::Issue, moved)])
        .await;
    c.holds(&h, c.issue, c.w.team).await;
    assert!(c.on(ModelKind::Comment, moved).await.is_empty());
}

async fn a_move_keeps_who_filed_the_issue_and_when(c: Ctx) {
    let before = c.row(ModelKind::Issue, c.issue).await.unwrap();
    let moved = Uuid::now_v7();
    // The app's copy names the person moving it, now.
    let copy = c.copy(c.issue, moved).await;
    c.as_user(c.w.owner, vec![copy, delete(ModelKind::Issue, c.issue)])
        .await;
    let new = c.row(ModelKind::Issue, moved).await.unwrap();
    for name in ["creator_id", "created_at"] {
        assert_eq!(new.get(name), before.get(name), "{name}");
    }
}

async fn the_order_of_the_two_ops_does_not_matter(c: Ctx) {
    let h = c.hang().await;
    let moved = Uuid::now_v7();
    let copy = c.copy(c.issue, moved).await;
    c.as_user(c.w.owner, vec![delete(ModelKind::Issue, c.issue), copy])
        .await;
    c.holds(&h, moved, c.other).await;
}

async fn a_delete_beside_an_unrelated_issue_still_deletes(c: Ctx) {
    let h = c.hang().await;
    let unrelated = Uuid::now_v7();
    let mut copy = c.copy(c.issue, unrelated).await;
    if let Op::Insert { fields, .. } = &mut copy {
        fields.insert("title".into(), Value::Str("Something else".into()));
    }
    c.as_user(c.w.owner, vec![copy, delete(ModelKind::Issue, c.issue)])
        .await;
    assert!(c.row(ModelKind::Comment, h.comment).await.is_none());
    assert!(c.row(ModelKind::Attachment, h.file).await.is_none());
    assert!(c.on(ModelKind::Comment, unrelated).await.is_empty());
}

async fn all(store: impl Fn() -> Arc<dyn Store>) {
    a_move_keeps_everything_and_so_does_undoing_it(setup(store(), false).await).await;
    a_move_keeps_who_filed_the_issue_and_when(setup(store(), true).await).await;
    the_order_of_the_two_ops_does_not_matter(setup(store(), false).await).await;
    a_delete_beside_an_unrelated_issue_still_deletes(setup(store(), false).await).await;
}

#[test]
fn moves_on_the_memory_store() {
    block_on(all(|| Arc::new(MemStore::new())));
}

#[sqlx::test(migrations = "../../migrations")]
async fn moves_on_postgres(pool: PgPool) {
    let store = PgStore::new(pool);
    all(|| Arc::new(store.clone())).await;
}
