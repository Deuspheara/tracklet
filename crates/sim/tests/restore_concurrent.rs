//! Undoing a delete brings back what others wrote at the same time (TRK-31): two real
//! `ClientCore`s against the real engine, with the delivery order chosen by hand.
//! Owns: the `World` harness (push = outbox to engine, pull = log to client).
//! Not allowed: random faults (the seeded simulation covers those).
use futures::executor::block_on;
use model::*;
use protocol::*;
use std::sync::Arc;
use sync_client::ClientCore;
use sync_server::testkit::*;
use sync_server::*;
use uuid::Uuid;

#[derive(Default)]
struct NullBus;
#[async_trait::async_trait]
impl bus::Bus for NullBus {
    async fn publish(&self, _s: &str, _p: Vec<u8>) -> Result<(), bus::BusError> {
        Ok(())
    }
    async fn subscribe(&self, _s: &str) -> Result<bus::BusStream, bus::BusError> {
        Ok(Box::pin(futures::stream::empty()))
    }
}

struct Harness {
    engine: Engine,
    store: MemStore,
    world: sync_server::testkit::World,
}

impl Harness {
    fn new() -> Harness {
        let store = MemStore::new();
        let engine = Engine::new(
            Arc::new(store.clone()),
            Arc::new(NullBus),
            Arc::new(ManualClock::default()),
        );
        let world = block_on(create_world(&engine, Uuid::now_v7(), Uuid::now_v7()));
        Harness {
            engine,
            store,
            world,
        }
    }

    fn user(&self, name: &str, role: i64) -> Uuid {
        let id = Uuid::now_v7();
        block_on(add_user(
            &self.engine,
            &self.world,
            id,
            name,
            role,
            &[self.world.team],
        ));
        id
    }

    /// A live client of `user`, bootstrapped now.
    fn client(&self, user: Uuid) -> ClientCore {
        let ctx = user_ctx(self.world.ws, user);
        let (sid, groups, rows) = block_on(self.engine.bootstrap(&ctx)).unwrap();
        let mut c = ClientCore::new(self.world.ws, user, Uuid::now_v7());
        c.install_bootstrap(sid, groups.clone(), rows);
        c.on_server(
            ServerMsg::Welcome {
                server_sync_id: sid,
                sync_groups: groups,
                min_retained_sync_id: 0,
                user_id: user,
            },
            0,
        );
        c
    }

    /// Send the client's outbox to the engine and deliver the replies. Returns the rejections.
    fn push(&self, c: &mut ClientCore) -> Vec<String> {
        let mut nacks = vec![];
        for msg in c.poll_outgoing() {
            let ClientMsg::Tx(t) = msg else { continue };
            let ctx = user_ctx(self.world.ws, c.user_id);
            let reply = block_on(self.engine.mutate(&ctx, t)).unwrap();
            if let ServerMsg::Nack { error, .. } = &reply {
                nacks.push(error.clone());
            }
            c.on_server(reply, 0);
        }
        nacks
    }

    /// Deliver everything the client has not seen yet.
    fn pull(&self, c: &mut ClientCore) {
        let ctx = user_ctx(self.world.ws, c.user_id);
        let last = block_on(self.store.last_sync_id(self.world.ws)).unwrap();
        let groups = c.groups.clone();
        for p in block_on(self.engine.range(&ctx, &groups, c.cursor, last)).unwrap() {
            c.on_server(ServerMsg::Delta(p), 0);
        }
    }

    fn server_text(&self, model: ModelKind, id: Uuid, field: &str) -> Option<String> {
        let row = block_on(self.store.get(self.world.ws, model, id)).unwrap()?;
        Some(text_of(&row, field))
    }

    /// An issue by the owner, then a comment by `author` on it, both on the server.
    fn issue_and_comment(&self, author: Uuid, body: &str) -> (Uuid, Uuid) {
        let (issue, comment) = (Uuid::now_v7(), Uuid::now_v7());
        let mut c = self.client(self.world.owner);
        let f = new_issue_fields(
            self.world.team,
            self.world.states[1],
            self.world.owner,
            "issue",
            &fracindex::first(),
        );
        c.mutate(
            vec![Op::Insert {
                model: ModelKind::Issue,
                id: issue,
                fields: f,
            }],
            0,
        )
        .unwrap();
        assert!(self.push(&mut c).is_empty());
        let mut a = self.client(author);
        a.mutate(vec![self.comment_insert(author, issue, comment, body)], 0)
            .unwrap();
        assert!(self.push(&mut a).is_empty());
        (issue, comment)
    }

    fn comment_insert(&self, author: Uuid, issue: Uuid, id: Uuid, body: &str) -> Op {
        Op::Insert {
            model: ModelKind::Comment,
            id,
            fields: Comment {
                id,
                team_id: self.world.team,
                issue_id: issue,
                author_id: author,
                body: LoroBytes(richtext::from_plain(body)),
                parent_id: None,
                created_at: 0,
            }
            .to_fields(),
        }
    }
}

fn text_of(row: &Row, field: &str) -> String {
    match row.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b),
        _ => String::new(),
    }
}

fn text(c: &ClientCore, model: ModelKind, id: Uuid, field: &str) -> Option<String> {
    c.pool.get(model, id).map(|r| text_of(r, field))
}

fn append(c: &mut ClientCore, model: ModelKind, id: Uuid, field: &str, s: &str) {
    c.edit_text(
        model,
        id,
        field,
        |now| Some((now.chars().count(), 0, s.to_string())),
        0,
    )
    .unwrap()
    .expect("changed");
}

fn delete(c: &mut ClientCore, model: ModelKind, id: Uuid) {
    c.mutate(vec![Op::Delete { model, id }], 0).unwrap();
}

/// Two devices of one author: `deleter` deletes the comment while `editor` extends it.
fn two_devices() -> (Harness, Uuid, ClientCore, ClientCore) {
    let h = Harness::new();
    let ada = h.user("ada", ROLE_MEMBER);
    let (_, comment) = h.issue_and_comment(ada, "ship it");
    let (deleter, editor) = (h.client(ada), h.client(ada));
    (h, comment, deleter, editor)
}

const C: ModelKind = ModelKind::Comment;

#[test]
fn undo_restores_an_edit_the_server_applied_before_the_delete() {
    let (h, id, mut a, mut b) = two_devices();
    delete(&mut a, C, id);
    append(&mut b, C, id, "body", " on Monday");
    assert!(h.push(&mut b).is_empty());
    assert!(h.push(&mut a).is_empty());
    h.pull(&mut a);
    a.undo(0).expect("undo the delete");
    assert!(h.push(&mut a).is_empty());
    h.pull(&mut a);
    h.pull(&mut b);
    let latest = Some("ship it on Monday".to_string());
    assert_eq!(h.server_text(C, id, "body"), latest);
    assert_eq!(text(&a, C, id, "body"), latest);
    assert_eq!(text(&b, C, id, "body"), latest);
    assert!(a.is_quiescent() && b.is_quiescent());
}

#[test]
fn undo_restores_an_edit_that_reached_the_server_after_the_delete() {
    let (h, id, mut a, mut b) = two_devices();
    delete(&mut a, C, id);
    append(&mut b, C, id, "body", " on Monday");
    assert!(h.push(&mut a).is_empty());
    assert!(h.push(&mut b).is_empty());
    h.pull(&mut a);
    h.pull(&mut b);
    assert_eq!(text(&b, C, id, "body"), None, "delete wins meanwhile");
    a.undo(0).expect("undo the delete");
    assert!(h.push(&mut a).is_empty());
    h.pull(&mut a);
    h.pull(&mut b);
    let latest = Some("ship it on Monday".to_string());
    assert_eq!(h.server_text(C, id, "body"), latest);
    assert_eq!(text(&a, C, id, "body"), latest);
    assert_eq!(text(&b, C, id, "body"), latest);
    assert!(a.is_quiescent() && b.is_quiescent());
}

#[test]
fn undo_queued_offline_with_the_delete_still_gets_the_latest_text() {
    let (h, id, mut a, mut b) = two_devices();
    delete(&mut a, C, id);
    a.undo(0).expect("undo while offline");
    append(&mut b, C, id, "body", " on Monday");
    assert!(h.push(&mut b).is_empty());
    assert!(h.push(&mut a).is_empty());
    h.pull(&mut a);
    h.pull(&mut b);
    let latest = Some("ship it on Monday".to_string());
    assert_eq!(h.server_text(C, id, "body"), latest);
    assert_eq!(text(&a, C, id, "body"), latest);
    assert_eq!(text(&b, C, id, "body"), latest);
}

#[test]
fn redoing_the_delete_is_refused_once_the_restored_comment_holds_new_text() {
    let (h, id, mut a, mut b) = two_devices();
    delete(&mut a, C, id);
    append(&mut b, C, id, "body", " on Monday");
    h.push(&mut a);
    h.push(&mut b);
    h.pull(&mut a);
    a.undo(0).unwrap();
    h.push(&mut a);
    h.pull(&mut a);
    assert_eq!(a.redo(0), None, "never deletes text this device never saw");
    assert!(text(&a, C, id, "body").is_some());
}

#[test]
fn a_restored_issue_keeps_a_description_written_during_the_delete() {
    let h = Harness::new();
    let ada = h.user("ada", ROLE_MEMBER);
    let (issue, _) = h.issue_and_comment(ada, "x");
    let (mut a, mut b) = (h.client(h.world.owner), h.client(ada));
    let i = ModelKind::Issue;
    delete(&mut a, i, issue);
    append(&mut b, i, issue, "description", "steps to reproduce");
    h.push(&mut a);
    h.push(&mut b);
    h.pull(&mut a);
    a.undo(0).unwrap();
    assert!(h.push(&mut a).is_empty());
    assert_eq!(
        h.server_text(i, issue, "description").as_deref(),
        Some("steps to reproduce")
    );
}

#[test]
fn someone_who_may_not_edit_the_comment_cannot_write_into_the_deleted_one() {
    let h = Harness::new();
    let ada = h.user("ada", ROLE_MEMBER);
    let eve = h.user("eve", ROLE_MEMBER);
    let (_, id) = h.issue_and_comment(ada, "mine");
    let (mut a, mut e) = (h.client(ada), h.client(eve));
    delete(&mut a, C, id);
    append(&mut e, C, id, "body", " and eve's");
    h.push(&mut a);
    assert_eq!(h.push(&mut e).len(), 1, "refused like on a live comment");
    h.pull(&mut a);
    a.undo(0).unwrap();
    h.push(&mut a);
    assert_eq!(h.server_text(C, id, "body").as_deref(), Some("mine"));
}

#[test]
fn reusing_a_deleted_id_does_not_reveal_the_old_text() {
    let h = Harness::new();
    let ada = h.user("ada", ROLE_MEMBER);
    let (issue, id) = h.issue_and_comment(ada, "secret");
    let mut a = h.client(ada);
    delete(&mut a, C, id);
    h.push(&mut a);
    // Someone else claims the id for a comment of their own.
    let eve = h.user("eve", ROLE_MEMBER);
    let mut e = h.client(eve);
    e.mutate(vec![h.comment_insert(eve, issue, id, "new")], 0)
        .unwrap();
    assert!(h.push(&mut e).is_empty());
    assert_eq!(h.server_text(C, id, "body").as_deref(), Some("new"));
}

#[test]
fn an_unrelated_body_replaces_the_deleted_one_instead_of_merging() {
    let h = Harness::new();
    let ada = h.user("ada", ROLE_MEMBER);
    let (issue, id) = h.issue_and_comment(ada, "old");
    let mut a = h.client(ada);
    delete(&mut a, C, id);
    h.push(&mut a);
    a.mutate(vec![h.comment_insert(ada, issue, id, "rewritten")], 0)
        .unwrap();
    assert!(h.push(&mut a).is_empty());
    assert_eq!(h.server_text(C, id, "body").as_deref(), Some("rewritten"));
}
