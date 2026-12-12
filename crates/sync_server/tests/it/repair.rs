//! `repair_integrity`: rows planted behind the engine's back (as an old server let them in) are
//! found, left alone by a dry run, repaired through the log, and gone on the second run.
//! Runs on the memory and Postgres stores.
use bus::{Bus, MemoryBus};
use futures::{FutureExt, StreamExt, executor::block_on};
use model::*;
use protocol::*;
use sqlx::PgPool;
use std::sync::Arc;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

struct Ctx {
    e: Engine,
    store: Arc<dyn Store>,
    bus: MemoryBus,
    w: World,
    /// A member of the open team only.
    eve: Uuid,
    team_b: Uuid,
    state_b: Uuid,
    /// An issue of the owner's team, and one of eve's.
    secret: Uuid,
    mine: Uuid,
}

fn row<E: Entity>(model: ModelKind, ws: Uuid, e: &E) -> Row {
    let mut r = Row::new(model, e.id(), e.to_fields());
    r.groups = groups_for(model, ws, r.id, &r.fields);
    r
}

fn insert<E: Entity>(model: ModelKind, e: &E) -> Op {
    Op::Insert {
        model,
        id: e.id(),
        fields: e.to_fields(),
    }
}

impl Ctx {
    async fn new(store: Arc<dyn Store>) -> Ctx {
        let bus = MemoryBus::new();
        let e = Engine::new(
            store.clone(),
            Arc::new(bus.clone()),
            Arc::new(ManualClock::default()),
        );
        let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
        let team_b = Uuid::now_v7();
        let ops = default_team_ops(team_b, "Open", "OPN", 0, &[w.owner]);
        e.mutate(&system_ctx(w.ws, w.owner), tx(ops)).await.unwrap();
        let eve = Uuid::now_v7();
        add_user(&e, &w, eve, "eve", ROLE_MEMBER, &[team_b]).await;
        let mut c = Ctx {
            state_b: Uuid::new_v5(&NS, format!("{team_b}/state/1").as_bytes()),
            e,
            store,
            bus,
            w,
            eve,
            team_b,
            secret: Uuid::nil(),
            mine: Uuid::nil(),
        };
        c.secret = c.new_issue(c.w.owner, c.w.team, c.w.states[1]).await;
        c.mine = c.new_issue(c.eve, c.team_b, c.state_b).await;
        c
    }

    async fn send(&self, user: Uuid, op: Op) {
        let r = self
            .e
            .mutate(&user_ctx(self.w.ws, user), tx(vec![op]))
            .await;
        assert!(
            matches!(r.as_ref().unwrap(), ServerMsg::Ack { .. }),
            "{r:?}"
        );
    }

    async fn new_issue(&self, actor: Uuid, team: Uuid, state: Uuid) -> Uuid {
        let id = Uuid::now_v7();
        let fields = new_issue_fields(team, state, actor, "issue", &fracindex::first());
        let model = ModelKind::Issue;
        self.send(actor, Op::Insert { model, id, fields }).await;
        id
    }

    fn comment(&self, author: Uuid, team: Uuid, issue: Uuid, parent: Option<Uuid>) -> Comment {
        Comment {
            id: Uuid::now_v7(),
            team_id: team,
            issue_id: issue,
            author_id: author,
            body: LoroBytes(richtext::from_plain("hi")),
            parent_id: parent,
            created_at: 0,
        }
    }

    fn reaction(&self, user: Uuid, team: Uuid, issue: Uuid, comment: Uuid) -> Reaction {
        Reaction {
            id: reaction_id(user, issue, Some(comment), "👍"),
            team_id: team,
            issue_id: issue,
            comment_id: Some(comment),
            user_id: user,
            emoji: "👍".into(),
            created_at: 0,
        }
    }

    fn notification(&self, user: Uuid, issue: Uuid) -> Notification {
        Notification {
            id: Uuid::now_v7(),
            user_id: user,
            kind: 1,
            issue_id: Some(issue),
            actor_id: self.w.owner,
            read_at: None,
            created_at: 0,
        }
    }

    fn triage(&self, user: Uuid, notification: Uuid) -> NotificationState {
        NotificationState {
            id: notification_state_id(notification),
            user_id: user,
            notification_id: notification,
            snoozed_until: None,
            archived_at: Some(1),
        }
    }

    /// Write rows without any check or log entry.
    async fn plant(&self, rows: Vec<Row>) {
        let mut t = self.store.begin(self.w.ws).await.unwrap();
        t.lock().await.unwrap();
        for r in rows {
            t.put(r).await.unwrap();
        }
        t.commit().await.unwrap();
    }

    async fn get(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }

    async fn last(&self) -> i64 {
        self.store.last_sync_id(self.w.ws).await.unwrap()
    }

    async fn repair(&self, apply: bool) -> RepairReport {
        self.e.repair_integrity(self.w.ws, apply).await.unwrap()
    }
}

/// Everything the current server accepts is left alone.
async fn healthy_data_is_untouched(c: Ctx) {
    let (owner, team) = (c.w.owner, c.w.team);
    let top = c.comment(owner, team, c.secret, None);
    c.send(owner, insert(ModelKind::Comment, &top)).await;
    let reply = c.comment(owner, team, c.secret, Some(top.id));
    c.send(owner, insert(ModelKind::Comment, &reply)).await;
    let like = c.reaction(owner, team, c.secret, top.id);
    c.send(owner, insert(ModelKind::Reaction, &like)).await;
    // A link across teams is fine, and so is a comment by an admin outside the team.
    let link = IssueRelation {
        id: Uuid::now_v7(),
        team_id: team,
        issue_id: c.secret,
        related_issue_id: c.mine,
        kind: 1,
    };
    c.send(owner, insert(ModelKind::IssueRelation, &link)).await;
    let admin = c.comment(owner, c.team_b, c.mine, None);
    c.send(owner, insert(ModelKind::Comment, &admin)).await;
    // A notification outlives its deleted issue so that undo brings it back whole.
    let gone = c.notification(owner, Uuid::now_v7());
    c.plant(vec![row(ModelKind::Notification, c.w.ws, &gone)])
        .await;
    let r = c.repair(false).await;
    assert_eq!((r.findings, r.unfixable), (vec![], vec![]));
}

async fn broken_rows_are_repaired_once(c: Ctx) {
    let ws = c.w.ws;
    let (owner, eve, team) = (c.w.owner, c.eve, c.w.team);
    let real = c.comment(owner, team, c.secret, None);
    c.send(owner, insert(ModelKind::Comment, &real)).await;

    // The owner's comment filed under the wrong team: moved.
    let misfiled = c.comment(owner, c.team_b, c.secret, None);
    // Eve planted one on an issue she cannot read, visible in her team: removed with its reaction.
    let planted = c.comment(eve, c.team_b, c.secret, None);
    let on_planted = c.reaction(eve, c.team_b, c.secret, planted.id);
    let orphan = c.comment(owner, team, Uuid::now_v7(), None);
    let crossed = c.comment(eve, c.team_b, c.mine, Some(real.id));
    let stray = c.reaction(eve, c.team_b, c.mine, real.id);
    let dead_link = IssueRelation {
        id: Uuid::now_v7(),
        team_id: team,
        issue_id: c.secret,
        related_issue_id: Uuid::now_v7(),
        kind: 1,
    };
    let foreign_label = Label {
        id: Uuid::now_v7(),
        team_id: Some(team),
        name: "secret".into(),
        color: "#fff".into(),
    };
    let foreign_cycle = Cycle {
        id: Uuid::now_v7(),
        team_id: team,
        number: 1,
        name: "c".into(),
        starts_at: 0,
        ends_at: 1,
    };
    let mut bad = c.get(ModelKind::Issue, c.mine).await.unwrap();
    for (k, v) in [
        ("state_id", Value::Id(c.w.states[3])),
        ("cycle_id", Value::Id(foreign_cycle.id)),
        ("label_ids", Value::Ids(vec![foreign_label.id])),
        ("delegate_agent_id", Value::Id(owner)),
        ("project_id", Value::Id(Uuid::now_v7())),
    ] {
        bad.fields.insert(k.into(), v);
    }
    let leak = c.notification(eve, c.secret);
    let leak_state = c.triage(eve, leak.id);
    let owners = c.notification(owner, c.secret);
    let squat = c.triage(eve, owners.id);
    let view = View {
        id: Uuid::now_v7(),
        owner_id: eve,
        team_id: None,
        name: "private".into(),
        filter: "{}".into(),
        shared: false,
    };
    let mut exposed = row(ModelKind::View, ws, &view);
    exposed.groups = vec![ws];

    let comments = [&misfiled, &planted, &orphan, &crossed];
    let mut rows: Vec<Row> = comments
        .iter()
        .map(|x| row(ModelKind::Comment, ws, *x))
        .collect();
    rows.extend([
        row(ModelKind::Reaction, ws, &on_planted),
        row(ModelKind::Reaction, ws, &stray),
        row(ModelKind::IssueRelation, ws, &dead_link),
        row(ModelKind::Label, ws, &foreign_label),
        row(ModelKind::Cycle, ws, &foreign_cycle),
        bad,
        row(ModelKind::Notification, ws, &leak),
        row(ModelKind::NotificationState, ws, &leak_state),
        row(ModelKind::Notification, ws, &owners),
        row(ModelKind::NotificationState, ws, &squat),
        exposed,
    ]);
    c.plant(rows).await;

    let before = c.last().await;
    let mut published = c.bus.subscribe(&Engine::subject(ws)).await.unwrap();
    let dry = c.repair(false).await;
    assert_eq!((dry.written, c.last().await), (0, before), "dry run");
    assert!(c.get(ModelKind::Comment, planted.id).await.is_some());

    let done = c.repair(true).await;
    assert_eq!(done.findings, dry.findings, "the dry run told the truth");
    assert_eq!(done.unfixable, vec![]);
    assert!(done.written > 0);
    assert_eq!(c.last().await, before + done.written as i64);

    let gone = [
        (ModelKind::Comment, planted.id),
        (ModelKind::Comment, orphan.id),
        (ModelKind::Reaction, on_planted.id),
        (ModelKind::Reaction, stray.id),
        (ModelKind::IssueRelation, dead_link.id),
        (ModelKind::Notification, leak.id),
        (ModelKind::NotificationState, squat.id),
    ];
    for (model, id) in gone {
        assert_eq!(c.get(model, id).await, None, "{}", model.name());
    }
    let moved = c.get(ModelKind::Comment, misfiled.id).await.unwrap();
    assert_eq!(moved.id_field("team_id"), Some(team));
    assert_eq!(moved.groups, vec![team]);
    let reply = c.get(ModelKind::Comment, crossed.id).await.unwrap();
    assert_eq!(reply.id_field("parent_id"), None);
    let issue = c.get(ModelKind::Issue, c.mine).await.unwrap();
    assert_eq!(
        issue.id_field("state_id"),
        Some(Uuid::new_v5(
            &NS,
            format!("{}/state/3", c.team_b).as_bytes()
        )),
        "the same status in its own team"
    );
    for f in ["cycle_id", "delegate_agent_id", "project_id"] {
        assert_eq!(issue.id_field(f), None, "{f}");
    }
    assert!(issue.ids("label_ids").is_empty());
    let view = c.get(ModelKind::View, view.id).await.unwrap();
    assert_eq!(view.groups, vec![eve]);
    assert!(c.get(ModelKind::Notification, owners.id).await.is_some());

    // The fixes are in the log, numbered without holes, and were published.
    let log = c.store.actions(ws, before, i64::MAX, 1000).await.unwrap();
    assert_eq!(log.len(), done.written);
    for (i, a) in log.iter().enumerate() {
        assert_eq!(a.sync_id, before + 1 + i as i64);
    }
    // The team that wrongly saw the row hears of its removal, the right one gets it.
    let of = |id: Uuid| log.iter().filter(move |a| a.model_id == id);
    let seen: Vec<(Action, Vec<Uuid>)> = of(misfiled.id)
        .map(|a| (a.action, a.groups.clone()))
        .collect();
    assert_eq!(
        seen,
        vec![
            (Action::Delete, vec![c.team_b]),
            (Action::Insert, vec![team])
        ]
    );
    let bytes = published
        .next()
        .now_or_never()
        .flatten()
        .expect("published");
    let packet: Packet = c.e.codec.decode(&bytes).unwrap();
    assert_eq!(
        (packet.from_sync_id, packet.to_sync_id),
        (before, c.last().await)
    );

    let again = c.repair(true).await;
    assert_eq!((again.findings, again.written), (vec![], 0), "idempotent");
    assert_eq!(c.last().await, before + done.written as i64);
}

#[test]
fn memory_healthy_data_is_untouched() {
    block_on(async { healthy_data_is_untouched(Ctx::new(Arc::new(MemStore::new())).await).await });
}

#[test]
fn memory_broken_rows_are_repaired_once() {
    block_on(async {
        broken_rows_are_repaired_once(Ctx::new(Arc::new(MemStore::new())).await).await
    });
}

#[sqlx::test(migrations = "../../migrations")]
async fn postgres_healthy_data_is_untouched(pool: PgPool) {
    healthy_data_is_untouched(Ctx::new(Arc::new(PgStore::new(pool))).await).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn postgres_broken_rows_are_repaired_once(pool: PgPool) {
    broken_rows_are_repaired_once(Ctx::new(Arc::new(PgStore::new(pool))).await).await;
}
