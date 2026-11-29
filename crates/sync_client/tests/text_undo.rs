//! Undo history of `ClientCore`: comment text edits are undoable steps that never remove someone
//! else's change, interleaved with field mutations.
use model::Entity as _;
use model::richtext;
use model::*;
use protocol::{Op, ServerMsg};
use sync_client::{ClientCore, Event};
use uuid::Uuid;

const TEAM: Uuid = Uuid::from_u128(2);
const ME: Uuid = Uuid::from_u128(3);

fn core() -> ClientCore {
    ClientCore::new(Uuid::from_u128(1), ME, Uuid::from_u128(4))
}

fn add_comment(c: &mut ClientCore, text: &str) -> Uuid {
    let id = c.new_id();
    let comment = Comment {
        id,
        team_id: TEAM,
        issue_id: Uuid::from_u128(5),
        author_id: ME,
        body: LoroBytes(richtext::from_plain(text)),
        parent_id: None,
        created_at: 0,
    };
    c.mutate(
        vec![Op::Insert {
            model: ModelKind::Comment,
            id,
            fields: comment.to_fields(),
        }],
        0,
    )
    .unwrap();
    id
}

fn bytes(c: &ClientCore, id: Uuid) -> Vec<u8> {
    match c.pool.get(ModelKind::Comment, id).unwrap().get("body") {
        Some(Value::Bytes(b)) => b.clone(),
        _ => panic!("no body"),
    }
}

fn text(c: &ClientCore, id: Uuid) -> String {
    richtext::to_plain(&bytes(c, id))
}

/// Replace the whole text, as one user edit.
fn edit(c: &mut ClientCore, id: Uuid, to: &str) {
    c.edit_text(
        ModelKind::Comment,
        id,
        "body",
        |now| Some((0, now.chars().count(), to.to_string())),
        0,
    )
    .unwrap()
    .expect("changed");
}

/// Somebody else's edit arrives: a splice made by another replica of the current value.
fn remote(c: &mut ClientCore, id: Uuid, pos: usize, len: usize, ins: &str) {
    let (update, _) = richtext::edit(&bytes(c, id), pos, len, ins);
    c.mutate_untracked(
        vec![Op::LoroUpdate {
            model: ModelKind::Comment,
            id,
            field: "body".into(),
            update,
        }],
        0,
    )
    .unwrap();
}

#[test]
fn comment_edit_undoes_and_redoes() {
    let mut c = core();
    let id = add_comment(&mut c, "first");
    edit(&mut c, id, "second");
    edit(&mut c, id, "third");
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "second");
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "first");
    c.redo(0).unwrap();
    c.redo(0).unwrap();
    assert_eq!(text(&c, id), "third");
    assert!(!c.can_redo());
}

#[test]
fn undo_keeps_a_remote_edit_that_arrived_in_between() {
    let mut c = core();
    let id = add_comment(&mut c, "ship it");
    c.edit_text(
        ModelKind::Comment,
        id,
        "body",
        |_| Some((0, 4, "hold".into())),
        0,
    )
    .unwrap();
    remote(&mut c, id, 7, 0, " on Monday");
    assert_eq!(text(&c, id), "hold it on Monday");
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "ship it on Monday");
    c.redo(0).unwrap();
    assert_eq!(text(&c, id), "hold it on Monday");
    remote(&mut c, id, 0, 0, "> ");
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "> ship it on Monday");
}

#[test]
fn undo_goes_out_as_an_update_in_the_outbox() {
    let mut c = core();
    let id = add_comment(&mut c, "a");
    edit(&mut c, id, "b");
    c.undo(0).unwrap();
    let last = c.pending_txs().last().unwrap().tx.ops.clone();
    assert!(matches!(last.as_slice(), [Op::LoroUpdate { .. }]));
}

#[test]
fn text_and_field_steps_unwind_in_order_through_delete() {
    let mut c = core();
    let id = add_comment(&mut c, "draft");
    edit(&mut c, id, "final");
    c.mutate(
        vec![Op::Delete {
            model: ModelKind::Comment,
            id,
        }],
        0,
    )
    .unwrap();
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "final", "delete undone");
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "draft", "edit undone on the restored comment");
    c.undo(0).unwrap();
    assert!(
        c.pool.get(ModelKind::Comment, id).is_none(),
        "creation undone"
    );
    c.redo(0).unwrap();
    c.redo(0).unwrap();
    assert_eq!(text(&c, id), "final");
}

#[test]
fn undoing_a_creation_never_deletes_someone_elses_text() {
    let mut c = core();
    let id = add_comment(&mut c, "mine");
    remote(&mut c, id, 4, 0, " and theirs");
    assert_eq!(c.undo(0), None);
    assert_eq!(text(&c, id), "mine and theirs");
    assert!(c.take_events().iter().any(|e| matches!(e, Event::Toast(_))));
}

#[test]
fn a_step_with_nothing_left_to_undo_falls_through_to_the_next() {
    let mut c = core();
    let a = add_comment(&mut c, "a");
    let b = add_comment(&mut c, "b");
    c.edit_text(
        ModelKind::Comment,
        a,
        "body",
        |_| Some((1, 0, "x".into())),
        0,
    )
    .unwrap();
    // Someone else removes the very text I added.
    remote(&mut c, a, 1, 1, "");
    c.undo(0).unwrap();
    assert!(c.pool.get(ModelKind::Comment, b).is_none(), "next step ran");
    assert_eq!(text(&c, a), "a");
}

#[test]
fn raw_text_updates_and_untracked_changes_stay_out_of_the_history() {
    let mut c = core();
    let id = add_comment(&mut c, "a");
    edit(&mut c, id, "b");
    c.undo(0).unwrap();
    remote(&mut c, id, 0, 0, "z");
    assert!(c.can_redo(), "an untracked change keeps redo");
    let (update, _) = richtext::edit(&bytes(&c, id), 0, 0, "q");
    c.mutate(
        vec![Op::LoroUpdate {
            model: ModelKind::Comment,
            id,
            field: "body".into(),
            update,
        }],
        0,
    )
    .unwrap();
    assert!(c.can_redo(), "nothing to revert, nothing recorded");
}

#[test]
fn a_rejected_edit_leaves_no_step_behind() {
    let mut c = core();
    let id = add_comment(&mut c, "a");
    edit(&mut c, id, "b");
    let tx = c.undo_head().unwrap();
    c.on_server(
        ServerMsg::Nack {
            tx_id: tx,
            error: "no".into(),
        },
        0,
    );
    assert_eq!(text(&c, id), "a", "rolled back");
    assert_ne!(c.undo_head(), Some(tx));
    edit(&mut c, id, "c");
    c.undo(0).unwrap();
    assert_eq!(text(&c, id), "a");
}
