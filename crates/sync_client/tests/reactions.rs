//! Reaction toggles in `ClientCore`: optimistic, undoable, tolerant of the same toggle arriving
//! from another device and of their target disappearing.
use model::Entity as _;
use model::*;
use protocol::{Action, Op, Packet, ServerMsg, SyncAction};
use sync_client::ClientCore;
use uuid::Uuid;

const WS: Uuid = Uuid::from_u128(1);
const TEAM: Uuid = Uuid::from_u128(2);
const ME: Uuid = Uuid::from_u128(3);
const ISSUE: Uuid = Uuid::from_u128(5);

/// A live client holding one issue.
fn core() -> ClientCore {
    let mut c = ClientCore::new(WS, ME, Uuid::from_u128(4));
    let mut issue = Row::new(ModelKind::Issue, ISSUE, Fields::new());
    issue.groups = vec![TEAM];
    c.install_bootstrap(1, vec![TEAM], vec![issue]);
    c
}

fn reaction() -> Reaction {
    Reaction {
        id: reaction_id(ME, ISSUE, None, "👍"),
        team_id: TEAM,
        issue_id: ISSUE,
        comment_id: None,
        user_id: ME,
        emoji: "👍".into(),
        created_at: 0,
    }
}

fn add(c: &mut ClientCore) -> Uuid {
    let r = reaction();
    c.mutate(
        vec![Op::Insert {
            model: ModelKind::Reaction,
            id: r.id,
            fields: r.to_fields(),
        }],
        0,
    )
    .unwrap()
}

fn remove(c: &mut ClientCore) {
    c.mutate(
        vec![Op::Delete {
            model: ModelKind::Reaction,
            id: reaction().id,
        }],
        0,
    )
    .unwrap();
}

fn on(c: &ClientCore) -> bool {
    c.pool.get(ModelKind::Reaction, reaction().id).is_some()
}

fn server(c: &mut ClientCore, model: ModelKind, id: Uuid, action: Action, data: Fields) {
    let to = c.cursor + 1;
    c.on_server(
        ServerMsg::Delta(Packet {
            from_sync_id: c.cursor,
            to_sync_id: to,
            actions: vec![SyncAction {
                sync_id: to,
                model,
                model_id: id,
                action,
                data,
                groups: vec![TEAM],
                row_groups: vec![],
                tx_id: Uuid::from_u128(99),
                actor_id: ME,
                ts: 0,
            }],
        }),
        0,
    );
}

#[test]
fn toggle_is_visible_at_once_and_undo_redo_follow() {
    let mut c = core();
    add(&mut c);
    assert!(on(&c), "optimistic");
    c.undo(0).unwrap();
    assert!(!on(&c));
    c.redo(0).unwrap();
    assert!(on(&c));
    remove(&mut c);
    assert!(!on(&c));
    c.undo(0).unwrap();
    assert!(on(&c), "undoing a removal puts the reaction back");
}

#[test]
fn the_same_toggle_from_another_device_does_not_duplicate_or_roll_back() {
    let mut c = core();
    let tx = add(&mut c);
    let r = reaction();
    server(
        &mut c,
        ModelKind::Reaction,
        r.id,
        Action::Insert,
        r.to_fields(),
    );
    assert_eq!(c.pool.all(ModelKind::Reaction).count(), 1);
    // the server accepts our copy without writing anything
    let head = c.cursor;
    c.on_server(
        ServerMsg::Ack {
            tx_id: tx,
            sync_id: head,
        },
        0,
    );
    assert!(on(&c));
    assert_eq!(c.pending_count(), 0);
}

#[test]
fn undo_does_not_resurrect_a_reaction_whose_issue_is_gone() {
    let mut c = core();
    add(&mut c);
    remove(&mut c);
    server(
        &mut c,
        ModelKind::Issue,
        ISSUE,
        Action::Delete,
        Fields::new(),
    );
    let pending = c.pending_count();
    c.undo(0);
    assert!(!on(&c));
    assert_eq!(c.pending_count(), pending, "nothing is sent for it");
}
