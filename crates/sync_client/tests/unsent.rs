//! Changes the server has not confirmed: none may vanish into an older one, and what is written
//! to disk must say which ones are done.
use model::*;
use protocol::{ClientMsg, ServerMsg, Transaction};
use sync_client::{ClientCore, Conn};
use uuid::Uuid;

const WS: Uuid = Uuid::from_u128(1);
const TEAM: Uuid = Uuid::from_u128(2);
const ME: Uuid = Uuid::from_u128(3);
const ISSUE: Uuid = Uuid::from_u128(5);

fn issue() -> Row {
    let mut row = Row::new(ModelKind::Issue, ISSUE, Fields::new());
    row.groups = vec![TEAM];
    row
}

fn core() -> ClientCore {
    let mut c = ClientCore::new(WS, ME, Uuid::from_u128(4));
    c.install_bootstrap(1, vec![TEAM], vec![issue()]);
    c.take_persist();
    c.conn = Conn::Live;
    c
}

fn type_title(c: &mut ClientCore, title: &str) -> Uuid {
    let f = Fields::from([("title".to_string(), Value::Str(title.into()))]);
    c.mutate_coalesced(ModelKind::Issue, ISSUE, f, 1).unwrap()
}

fn send(c: &mut ClientCore) -> Vec<Transaction> {
    c.poll_outgoing()
        .into_iter()
        .filter_map(|m| match m {
            ClientMsg::Tx(t) => Some(t),
            _ => None,
        })
        .collect()
}

#[test]
fn an_edit_never_sent_still_takes_the_next_keystrokes() {
    let mut c = core();
    c.on_disconnect();
    assert_eq!(type_title(&mut c, "a"), type_title(&mut c, "ab"));
}

#[test]
fn an_edit_made_after_a_lost_connection_is_not_folded_into_a_sent_one() {
    let mut c = core();
    let first = type_title(&mut c, "a");
    assert_eq!(send(&mut c).len(), 1);
    // The answer never arrives: the server may or may not have applied it.
    c.on_disconnect();
    assert_ne!(type_title(&mut c, "ab"), first, "same id: the old answer");
    c.conn = Conn::Live;
    assert_eq!(send(&mut c).len(), 2);
}

#[test]
fn an_edit_made_after_a_restart_is_not_folded_into_a_restored_one() {
    let mut c = core();
    let first = type_title(&mut c, "a");
    let outbox = send(&mut c);
    let mut again = ClientCore::new(WS, ME, Uuid::from_u128(4));
    again.hydrate(vec![issue()], 1, vec![TEAM], outbox);
    assert_ne!(type_title(&mut again, "ab"), first);
}

#[test]
fn a_bootstrap_keeps_the_removals_still_to_be_written() {
    let mut c = core();
    let id = type_title(&mut c, "a");
    let mut waiting = c.take_persist();
    send(&mut c);
    c.on_server(
        ServerMsg::Ack {
            tx_id: id,
            sync_id: 1,
        },
        2,
    );
    // Not yet taken when the bootstrap lands.
    c.install_bootstrap(9, vec![TEAM], vec![issue()]);
    let boot = c.take_persist();
    assert_eq!(boot.outbox_del, vec![id]);
    waiting.merge(boot);
    assert!(waiting.replace_all);
    assert!(waiting.outbox_put.is_empty());
    assert_eq!(waiting.outbox_del, vec![id]);
}

#[test]
fn merging_a_bootstrap_batch_keeps_the_earlier_removals() {
    let mut c = core();
    let id = type_title(&mut c, "a");
    c.take_persist();
    send(&mut c);
    c.on_server(
        ServerMsg::Ack {
            tx_id: id,
            sync_id: 1,
        },
        2,
    );
    let mut waiting = c.take_persist();
    c.install_bootstrap(9, vec![TEAM], vec![issue()]);
    waiting.merge(c.take_persist());
    assert_eq!(waiting.outbox_del, vec![id]);
}
