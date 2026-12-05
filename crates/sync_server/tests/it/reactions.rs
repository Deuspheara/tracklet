//! `Reaction`: personal rows with deterministic ids, issue visibility, cascades, convergence of
//! concurrent toggles, author notifications, comment restore, team moves and delivery to older
//! clients. Scenarios run on the memory and Postgres
//! stores.
use crate::common;
use bus::{Bus, MemoryBus};
use common::insert_issue;
use futures::StreamExt;
use futures::executor::block_on;
use model::richtext;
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
    bus: MemoryBus,
    w: World,
    bob: Uuid,
    issue: Uuid,
    comment: Uuid,
}

async fn setup(store: Arc<dyn Store>) -> Ctx {
    let bus = MemoryBus::new();
    let e = Arc::new(Engine::new(
        store.clone(),
        Arc::new(bus.clone()),
        Arc::new(ManualClock::default()),
    ));
    let w = create_world(&e, Uuid::now_v7(), Uuid::now_v7()).await;
    let bob = Uuid::now_v7();
    add_user(&e, &w, bob, "bob", ROLE_MEMBER, &[w.team]).await;
    let (issue, t) = insert_issue(&w, w.owner, "reactions");
    let owner = user_ctx(w.ws, w.owner);
    ack(e.mutate(&owner, t).await.unwrap());
    let comment = Uuid::now_v7();
    let c = Comment {
        id: comment,
        team_id: w.team,
        issue_id: issue,
        author_id: w.owner,
        body: LoroBytes(richtext::from_plain("hello")),
        parent_id: None,
        created_at: 0,
    };
    ack(e
        .mutate(&owner, insert(ModelKind::Comment, &c))
        .await
        .unwrap());
    Ctx {
        e,
        store,
        bus,
        w,
        bob,
        issue,
        comment,
    }
}

fn insert<E: Entity>(model: ModelKind, e: &E) -> Transaction {
    tx(vec![Op::Insert {
        model,
        id: e.id(),
        fields: e.to_fields(),
    }])
}

fn delete(model: ModelKind, id: Uuid) -> Transaction {
    tx(vec![Op::Delete { model, id }])
}

fn reaction(c: &Ctx, user: Uuid, comment: Option<Uuid>, emoji: &str) -> Reaction {
    Reaction {
        id: reaction_id(user, c.issue, comment, emoji),
        team_id: c.w.team,
        issue_id: c.issue,
        comment_id: comment,
        user_id: user,
        emoji: emoji.into(),
        created_at: 0,
    }
}

fn ack(m: ServerMsg) -> i64 {
    match m {
        ServerMsg::Ack { sync_id, .. } => sync_id,
        other => panic!("expected Ack, got {other:?}"),
    }
}

fn nack(m: ServerMsg) -> String {
    match m {
        ServerMsg::Nack { error, .. } => error,
        other => panic!("expected Nack, got {other:?}"),
    }
}

impl Ctx {
    async fn send(&self, user: Uuid, t: Transaction) -> ServerMsg {
        self.e.mutate(&user_ctx(self.w.ws, user), t).await.unwrap()
    }
    async fn add(&self, actor: Uuid, r: &Reaction) -> ServerMsg {
        self.send(actor, insert(ModelKind::Reaction, r)).await
    }
    async fn remove(&self, actor: Uuid, id: Uuid) -> ServerMsg {
        self.send(actor, delete(ModelKind::Reaction, id)).await
    }
    async fn exists(&self, id: Uuid) -> bool {
        self.store
            .get(self.w.ws, ModelKind::Reaction, id)
            .await
            .unwrap()
            .is_some()
    }
    async fn head(&self) -> i64 {
        self.store.last_sync_id(self.w.ws).await.unwrap()
    }
}

/// Two devices toggling the same reaction converge on one row; toggles are idempotent.
async fn toggles_scenario(c: Ctx) {
    for target in [None, Some(c.comment)] {
        let r = reaction(&c, c.bob, target, "👍");
        ack(c.add(c.bob, &r).await);
        let head = c.head().await;
        // the second device adds the same reaction (its own transaction id)
        ack(c.add(c.bob, &r).await);
        assert_eq!(c.head().await, head, "a repeated toggle writes nothing");
        // the same emoji without the presentation selector is the same reaction
        let heart = reaction(&c, c.bob, target, "❤️");
        ack(c.add(c.bob, &heart).await);
        ack(c.add(c.bob, &reaction(&c, c.bob, target, "❤")).await);
        let mine: Vec<_> = c
            .store
            .by_index(c.w.ws, ModelKind::Reaction, "issue_id", c.issue)
            .await
            .unwrap()
            .into_iter()
            .filter(|x| x.id_field("comment_id") == target)
            .collect();
        assert_eq!(mine.len(), 2, "one row per (user, target, emoji)");
        ack(c.remove(c.bob, r.id).await);
        ack(c.remove(c.bob, r.id).await);
        assert!(!c.exists(r.id).await, "removing twice is fine");
        // off then on again
        ack(c.add(c.bob, &r).await);
        assert!(c.exists(r.id).await);
        // two people with the same emoji are two rows
        let owners = reaction(&c, c.w.owner, target, "👍");
        ack(c.add(c.w.owner, &owners).await);
        assert!(c.exists(owners.id).await && c.exists(r.id).await);
    }
}

async fn authz_scenario(c: Ctx) {
    let mine = reaction(&c, c.bob, None, "🎉");
    // nobody reacts in someone else's name, not even the owner
    nack(c.add(c.w.owner, &mine).await);
    ack(c.add(c.bob, &mine).await);
    assert!(
        nack(c.remove(c.w.owner, mine.id).await).contains("not your reaction"),
        "admins cannot remove other people's reactions"
    );
    // repeating someone else's insert is refused too (no silent success)
    nack(c.add(c.w.owner, &mine).await);
    // rows are immutable
    let mut f = Fields::new();
    f.insert("emoji".into(), Value::Str("👀".into()));
    nack(
        c.send(
            c.bob,
            tx(vec![Op::Update {
                model: ModelKind::Reaction,
                id: mine.id,
                fields: f,
            }]),
        )
        .await,
    );
    // forged id, plain text, missing target
    let mut forged = reaction(&c, c.bob, None, "👀");
    forged.id = Uuid::now_v7();
    nack(c.add(c.bob, &forged).await);
    nack(c.add(c.bob, &reaction(&c, c.bob, None, "nice")).await);
    nack(
        c.add(c.bob, &reaction(&c, c.bob, Some(Uuid::now_v7()), "👀"))
            .await,
    );

    // Private team rules: an outsider cannot react on its issues, whatever team the row claims.
    let eve = Uuid::now_v7();
    let other = Uuid::now_v7();
    ack(c
        .e
        .mutate(
            &system_ctx(c.w.ws, c.w.owner),
            tx(default_team_ops(other, "Other", "OTH", 0, &[])),
        )
        .await
        .unwrap());
    add_user(&c.e, &c.w, eve, "eve", ROLE_MEMBER, &[other]).await;
    nack(c.add(eve, &reaction(&c, eve, None, "👀")).await);
    nack(c.add(eve, &reaction(&c, eve, Some(c.comment), "👀")).await);
    let mut smuggled = reaction(&c, eve, None, "👀");
    smuggled.team_id = other;
    // (the issue is not even admitted to exist; someone who reads it is told why)
    assert!(nack(c.add(eve, &smuggled).await).contains("missing issue"));
    let mut mislabelled = reaction(&c, c.w.owner, None, "👀");
    mislabelled.team_id = other;
    assert!(nack(c.add(c.w.owner, &mislabelled).await).contains("team"));
    nack(c.remove(eve, mine.id).await);
    // a comment of another issue
    let (second, t) = insert_issue(&c.w, c.w.owner, "second");
    ack(c.send(c.w.owner, t).await);
    let mut crossed = reaction(&c, c.bob, Some(c.comment), "👀");
    crossed.issue_id = second;
    crossed.id = reaction_id(c.bob, second, Some(c.comment), "👀");
    assert!(nack(c.add(c.bob, &crossed).await).contains("different issue"));
    // the outsider reads none of it
    let rows = c.e.bootstrap(&user_ctx(c.w.ws, eve)).await.unwrap().2;
    assert!(rows.iter().all(|r| r.model != ModelKind::Reaction));
    let rows = c.e.bootstrap(&user_ctx(c.w.ws, c.bob)).await.unwrap().2;
    assert_eq!(
        rows.iter()
            .filter(|r| r.model == ModelKind::Reaction)
            .count(),
        1
    );
    // a comment-scoped token may react, a read-only one may not
    let mut scoped = user_ctx(c.w.ws, c.bob);
    scoped.scopes = Scopes::parse("read comment");
    let r = reaction(&c, c.bob, None, "🚀");
    ack(c
        .e
        .mutate(&scoped, insert(ModelKind::Reaction, &r))
        .await
        .unwrap());
    scoped.scopes = Scopes::READ_ONLY;
    nack(
        c.e.mutate(&scoped, delete(ModelKind::Reaction, r.id))
            .await
            .unwrap(),
    );
    // leaving the team takes the right to touch the reaction with it
    let membership = Uuid::new_v5(&NS, format!("{}/member/{}", c.w.team, c.bob).as_bytes());
    ack(c
        .send(c.w.owner, delete(ModelKind::Membership, membership))
        .await);
    nack(c.remove(c.bob, r.id).await);
}

async fn cascade_scenario(c: Ctx) {
    let on_issue = reaction(&c, c.bob, None, "👍");
    let on_comment = reaction(&c, c.bob, Some(c.comment), "👍");
    let by_owner = reaction(&c, c.w.owner, Some(c.comment), "👀");
    ack(c.add(c.bob, &on_issue).await);
    ack(c.add(c.bob, &on_comment).await);
    ack(c.add(c.w.owner, &by_owner).await);
    // deleting the comment takes every reaction on it, and says so in the log
    let before = c.head().await;
    ack(c
        .send(c.w.owner, delete(ModelKind::Comment, c.comment))
        .await);
    assert!(!c.exists(on_comment.id).await && !c.exists(by_owner.id).await);
    assert!(c.exists(on_issue.id).await);
    let acts = c
        .store
        .actions(c.w.ws, before, i64::MAX, 100)
        .await
        .unwrap();
    assert_eq!(
        acts.iter()
            .filter(|a| a.model == ModelKind::Reaction && a.action == Action::Delete)
            .count(),
        2
    );
    // an offline reaction on the deleted comment is refused
    nack(c.add(c.bob, &on_comment).await);
    // deleting the issue takes the rest (including those of its comments)
    let again = Uuid::now_v7();
    let cm = Comment {
        id: again,
        team_id: c.w.team,
        issue_id: c.issue,
        author_id: c.w.owner,
        body: LoroBytes::default(),
        parent_id: None,
        created_at: 0,
    };
    ack(c.send(c.w.owner, insert(ModelKind::Comment, &cm)).await);
    let deep = reaction(&c, c.bob, Some(again), "🚀");
    ack(c.add(c.bob, &deep).await);
    ack(c.send(c.w.owner, delete(ModelKind::Issue, c.issue)).await);
    assert!(!c.exists(on_issue.id).await && !c.exists(deep.id).await);
}

fn hello(schema_hash: u64, last_sync_id: i64) -> ClientMsg {
    ClientMsg::Hello {
        protocol_version: PROTOCOL_VERSION,
        schema_hash,
        last_sync_id,
        client_id: Uuid::now_v7(),
        token: String::new(),
    }
}

fn actions(msgs: &[ServerMsg]) -> Vec<&SyncAction> {
    msgs.iter()
        .filter_map(|m| match m {
            ServerMsg::Delta(p) => Some(&p.actions),
            _ => None,
        })
        .flatten()
        .collect()
}

/// A client built before reactions stays connected: catch-up, live pushes, ranges and group
/// snapshots skip the rows it cannot decode while its cursor keeps advancing.
async fn legacy_client_scenario(c: Ctx) {
    let start = c.head().await;
    ack(c.add(c.bob, &reaction(&c, c.bob, None, "👍")).await);
    let reacted = c.head().await;
    let owner = user_ctx(c.w.ws, c.w.owner);
    let legacy = ClientSchema::LEGACY.hash();
    assert_ne!(legacy, SCHEMA_HASH);
    let (mut old, out) = Session::hello(c.e.clone(), owner.clone(), &hello(legacy, start))
        .await
        .expect("the previous release is accepted");
    assert!(
        actions(&out).is_empty(),
        "catch-up is filtered: no reaction, and no notification the build cannot word"
    );
    assert!(
        out.iter()
            .any(|m| matches!(m, ServerMsg::Delta(p) if p.to_sync_id == reacted)),
        "the cursor still advances"
    );
    let (mut new, out) = Session::hello(c.e.clone(), owner.clone(), &hello(SCHEMA_HASH, start))
        .await
        .unwrap();
    assert_eq!(actions(&out).len(), 2, "the reaction and its notification");

    let mut sub = c.bus.subscribe(&Engine::subject(c.w.ws)).await.unwrap();
    let mut mixed = insert_issue(&c.w, c.w.owner, "next").1;
    let r = reaction(&c, c.w.owner, None, "👀");
    mixed.ops.extend(insert(ModelKind::Reaction, &r).ops);
    ack(c.send(c.w.owner, mixed).await);
    let pkt: Packet = c.e.codec.decode(&sub.next().await.unwrap()).unwrap();
    let to = pkt.to_sync_id;
    let seen_old = old.on_bus(pkt.clone()).await;
    let seen_new = new.on_bus(pkt).await;
    assert!(
        actions(&seen_old)
            .iter()
            .all(|a| a.model != ModelKind::Reaction)
    );
    assert!(
        actions(&seen_old)
            .iter()
            .any(|a| a.model == ModelKind::Issue)
    );
    assert!(
        actions(&seen_new)
            .iter()
            .any(|a| a.model == ModelKind::Reaction)
    );
    assert!(matches!(&seen_old[0], ServerMsg::Delta(p) if p.to_sync_id == to));
    let ranged = old
        .on_client(ClientMsg::Range {
            from_exclusive: start,
            to_inclusive: to,
        })
        .await;
    assert!(
        actions(&ranged)
            .iter()
            .all(|a| a.model != ModelKind::Reaction)
    );

    // gaining a team: the group snapshot is filtered too
    let eve = Uuid::now_v7();
    add_user(&c.e, &c.w, eve, "eve", ROLE_MEMBER, &[]).await;
    let eve_ctx = user_ctx(c.w.ws, eve);
    let (mut late, _) = Session::hello(c.e.clone(), eve_ctx, &hello(legacy, c.head().await))
        .await
        .unwrap();
    let mut sub = c.bus.subscribe(&Engine::subject(c.w.ws)).await.unwrap();
    let mid = Uuid::now_v7();
    let m = Membership {
        id: mid,
        user_id: eve,
        team_id: Some(c.w.team),
        role: ROLE_MEMBER,
    };
    ack(c.send(c.w.owner, insert(ModelKind::Membership, &m)).await);
    let pkt: Packet = c.e.codec.decode(&sub.next().await.unwrap()).unwrap();
    let out = late.on_bus(pkt).await;
    let rows = out
        .iter()
        .find_map(|m| match m {
            ServerMsg::GroupSnapshot { rows, .. } => Some(rows),
            _ => None,
        })
        .expect("group snapshot");
    assert!(rows.iter().any(|r| r.model == ModelKind::Issue));
    assert!(rows.iter().all(|r| r.model != ModelKind::Reaction));
}

impl Ctx {
    async fn row(&self, model: ModelKind, id: Uuid) -> Option<Row> {
        self.store.get(self.w.ws, model, id).await.unwrap()
    }
    /// The notifications about reactions that `user` has.
    async fn notices(&self, user: Uuid) -> Vec<Row> {
        let mut rows = self
            .store
            .by_index(self.w.ws, ModelKind::Notification, "user_id", user)
            .await
            .unwrap();
        rows.retain(|r| r.int("kind") == NOTIFICATION_REACTION);
        rows
    }
    async fn member(&self, name: &str) -> Uuid {
        let id = Uuid::now_v7();
        add_user(&self.e, &self.w, id, name, ROLE_MEMBER, &[self.w.team]).await;
        id
    }
}

fn update(model: ModelKind, id: Uuid, field: &str, value: Value) -> Transaction {
    let mut f = Fields::new();
    f.insert(field.into(), value);
    tx(vec![Op::Update {
        model,
        id,
        fields: f,
    }])
}

/// The author hears about reactions once per target: later ones update the same row, and it goes
/// away with the last of somebody else's.
async fn notices_scenario(c: Ctx) {
    let owner = c.w.owner;
    let eve = c.member("eve").await;
    let id = reaction_notification_id(owner, c.issue, None);
    // my own reaction is not news
    ack(c.add(owner, &reaction(&c, owner, None, "👍")).await);
    assert!(c.notices(owner).await.is_empty());

    let first = reaction(&c, c.bob, None, "👍");
    ack(c.add(c.bob, &first).await);
    let n = c.notices(owner).await;
    assert_eq!(n.len(), 1);
    assert_eq!((n[0].id, n[0].id_field("actor_id")), (id, Some(c.bob)));
    assert_eq!(n[0].id_field("issue_id"), Some(c.issue));
    assert!(c.notices(c.bob).await.is_empty());

    // read and archived; the same person adding another emoji changes nothing
    ack(c
        .send(
            owner,
            update(ModelKind::Notification, id, "read_at", Value::Int(5)),
        )
        .await);
    let state = NotificationState {
        id: notification_state_id(id),
        user_id: owner,
        notification_id: id,
        snoozed_until: None,
        archived_at: Some(6),
    };
    ack(c
        .send(owner, insert(ModelKind::NotificationState, &state))
        .await);
    let second = reaction(&c, c.bob, None, "🎉");
    ack(c.add(c.bob, &second).await);
    let n = c.notices(owner).await;
    assert_eq!(n[0].int("read_at"), 5, "still read");

    // somebody else: the same row is news again, and back in the inbox
    let eves = reaction(&c, eve, None, "👍");
    ack(c.add(eve, &eves).await);
    let n = c.notices(owner).await;
    assert_eq!(n.len(), 1, "grouped");
    assert_eq!(n[0].id_field("actor_id"), Some(eve));
    assert!(n[0].get("read_at").is_some_and(Value::is_null));
    let s = c.row(ModelKind::NotificationState, state.id).await.unwrap();
    assert!(s.get("archived_at").is_some_and(Value::is_null));

    // the named person leaves: the notification names someone who is still there
    ack(c.remove(eve, eves.id).await);
    assert_eq!(c.notices(owner).await[0].id_field("actor_id"), Some(c.bob));
    ack(c.remove(c.bob, first.id).await);
    assert_eq!(c.notices(owner).await.len(), 1);
    ack(c.remove(c.bob, second.id).await);
    assert!(c.notices(owner).await.is_empty(), "nothing left to report");
    assert!(
        c.row(ModelKind::NotificationState, state.id)
            .await
            .is_none()
    );

    // a comment has its own notification, which goes with the comment
    ack(c
        .add(c.bob, &reaction(&c, c.bob, Some(c.comment), "👀"))
        .await);
    ack(c.add(c.bob, &first).await);
    assert_eq!(c.notices(owner).await.len(), 2);
    ack(c.send(owner, delete(ModelKind::Comment, c.comment)).await);
    let n = c.notices(owner).await;
    assert_eq!(n.iter().map(|r| r.id).collect::<Vec<_>>(), vec![id]);
    // and the issue's goes with the issue
    ack(c.send(owner, delete(ModelKind::Issue, c.issue)).await);
    assert!(c.notices(owner).await.is_empty());
}

/// Authors who cannot read the issue are not told about it.
async fn notices_stay_inside_the_team_scenario(c: Ctx) {
    let eve = c.member("eve").await;
    let (issue, t) = insert_issue(&c.w, eve, "eve's");
    ack(c.send(eve, t).await);
    let membership = Uuid::new_v5(&NS, format!("{}/member/{eve}", c.w.team).as_bytes());
    ack(c
        .send(c.w.owner, delete(ModelKind::Membership, membership))
        .await);
    let r = Reaction {
        id: reaction_id(c.bob, issue, None, "👍"),
        issue_id: issue,
        ..reaction(&c, c.bob, None, "👍")
    };
    ack(c.add(c.bob, &r).await);
    assert!(c.notices(eve).await.is_empty());
}

/// Restoring a deleted comment brings back everyone's reactions, only for its author.
async fn restore_scenario(c: Ctx) {
    let owner = c.w.owner;
    let theirs = reaction(&c, c.bob, Some(c.comment), "👍");
    let mine = reaction(&c, owner, Some(c.comment), "👀");
    ack(c.add(c.bob, &theirs).await);
    ack(c.add(owner, &mine).await);
    let row = c.row(ModelKind::Comment, c.comment).await.unwrap();
    // what the desktop sends: my reaction explicitly, then the comment
    let mut t = delete(ModelKind::Reaction, mine.id);
    t.ops.extend(delete(ModelKind::Comment, c.comment).ops);
    ack(c.send(owner, t).await);
    assert!(!c.exists(theirs.id).await);

    // somebody else reusing the id gets none of them
    let mut forged = row.fields.clone();
    forged.insert("author_id".into(), Value::Id(c.bob));
    let steal = Op::Insert {
        model: ModelKind::Comment,
        id: c.comment,
        fields: forged,
    };
    ack(c.send(c.bob, tx(vec![steal])).await);
    assert!(!c.exists(theirs.id).await);
    ack(c.send(c.bob, delete(ModelKind::Comment, c.comment)).await);

    // delete the original again after restoring it once more, to restore from a clean slate
    let other = Uuid::now_v7();
    let mut f = row.fields.clone();
    f.insert("id".into(), Value::Id(other));
    let make = Op::Insert {
        model: ModelKind::Comment,
        id: other,
        fields: f.clone(),
    };
    ack(c.send(owner, tx(vec![make.clone()])).await);
    let theirs = reaction(&c, c.bob, Some(other), "👍");
    let mine = reaction(&c, owner, Some(other), "👀");
    ack(c.add(c.bob, &theirs).await);
    ack(c.add(owner, &mine).await);
    let mut t = delete(ModelKind::Reaction, mine.id);
    t.ops.extend(delete(ModelKind::Comment, other).ops);
    ack(c.send(owner, t).await);
    let before = c.head().await;
    let mut undo = tx(vec![make]);
    undo.ops.extend(insert(ModelKind::Reaction, &mine).ops);
    ack(c.send(owner, undo).await);
    assert!(c.exists(theirs.id).await && c.exists(mine.id).await);
    let acts = c
        .store
        .actions(c.w.ws, before, i64::MAX, 100)
        .await
        .unwrap();
    assert_eq!(
        acts.iter()
            .filter(|a| a.model == ModelKind::Reaction && a.action == Action::Insert)
            .count(),
        2,
        "clients are told about both"
    );
}

/// A move (delete here, same title there, one transaction) keeps the issue's reactions, and so
/// does undoing it.
async fn move_scenario(c: Ctx) {
    let owner = c.w.owner;
    let other = Uuid::now_v7();
    ack(c
        .e
        .mutate(
            &system_ctx(c.w.ws, owner),
            tx(default_team_ops(other, "Other", "OTH", 0, &[owner])),
        )
        .await
        .unwrap());
    let theirs = reaction(&c, c.bob, None, "👍");
    let mine = reaction(&c, owner, None, "🎉");
    ack(c.add(c.bob, &theirs).await);
    ack(c.add(owner, &mine).await);
    let old = c.row(ModelKind::Issue, c.issue).await.unwrap();
    let moved = Uuid::now_v7();
    let state = Uuid::new_v5(&NS, format!("{other}/state/1").as_bytes());
    let mut f = old.fields.clone();
    f.insert("id".into(), Value::Id(moved));
    f.insert("team_id".into(), Value::Id(other));
    f.insert("state_id".into(), Value::Id(state));
    let insert_moved = Op::Insert {
        model: ModelKind::Issue,
        id: moved,
        fields: f.clone(),
    };
    let mut t = tx(vec![insert_moved]);
    t.ops.extend(delete(ModelKind::Issue, c.issue).ops);
    ack(c.send(owner, t).await);
    for (user, emoji) in [(c.bob, "👍"), (owner, "🎉")] {
        let r = c
            .row(ModelKind::Reaction, reaction_id(user, moved, None, emoji))
            .await
            .expect("carried");
        assert_eq!(r.id_field("team_id"), Some(other));
        assert_eq!(r.groups, vec![other]);
    }
    assert!(!c.exists(theirs.id).await);

    // undo: the original comes back and the new one goes
    let mut undo = tx(vec![Op::Insert {
        model: ModelKind::Issue,
        id: c.issue,
        fields: old.fields.clone(),
    }]);
    undo.ops.extend(delete(ModelKind::Issue, moved).ops);
    ack(c.send(owner, undo).await);
    assert!(c.exists(theirs.id).await && c.exists(mine.id).await);

    // an unrelated issue created while deleting one inherits nothing
    let unrelated = Uuid::now_v7();
    f.insert("id".into(), Value::Id(unrelated));
    f.insert("title".into(), Value::Str("something else".into()));
    let mut t = tx(vec![Op::Insert {
        model: ModelKind::Issue,
        id: unrelated,
        fields: f,
    }]);
    t.ops.extend(delete(ModelKind::Issue, c.issue).ops);
    ack(c.send(owner, t).await);
    let left = c
        .store
        .by_index(c.w.ws, ModelKind::Reaction, "issue_id", unrelated)
        .await
        .unwrap();
    assert!(left.is_empty());
}

macro_rules! scenarios {
    ($($mem:ident, $pg:ident => $run:ident;)*) => {$(
        #[test]
        fn $mem() {
            block_on(async { $run(setup(Arc::new(MemStore::new())).await).await });
        }
        #[sqlx::test(migrations = "../../migrations")]
        async fn $pg(pool: PgPool) {
            $run(setup(Arc::new(PgStore::new(pool))).await).await;
        }
    )*};
}

scenarios! {
    concurrent_toggles_converge, pg_concurrent_toggles_converge => toggles_scenario;
    only_the_author_writes_within_the_team, pg_only_the_author_writes_within_the_team => authz_scenario;
    comment_and_issue_deletes_cascade, pg_comment_and_issue_deletes_cascade => cascade_scenario;
    older_clients_are_not_sent_reactions, pg_older_clients_are_not_sent_reactions => legacy_client_scenario;
    authors_get_one_notification_per_target, pg_authors_get_one_notification_per_target => notices_scenario;
    notices_stay_inside_the_team, pg_notices_stay_inside_the_team => notices_stay_inside_the_team_scenario;
    restored_comments_get_their_reactions_back, pg_restored_comments_get_their_reactions_back => restore_scenario;
    moved_issues_keep_their_reactions, pg_moved_issues_keep_their_reactions => move_scenario;
}
