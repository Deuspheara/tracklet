//! Opening a database written by another format or workspace.
use super::*;

/// The database, as the key-value store would hold it.
type Db = BTreeMap<String, Vec<u8>>;

/// What `WebStore::open` does with the entries.
fn open(db: &mut Db, workspace: Uuid) -> Option<LoadedState> {
    let entries: Vec<_> = db.clone().into_iter().collect();
    let changes = prepare(&entries, workspace);
    let entries = applied(entries, changes);
    *db = entries.iter().cloned().collect();
    let mut mem = Mem::default();
    parse(entries, &mut mem).unwrap();
    mem.loaded
}

fn insert(title: &str) -> Transaction {
    Transaction {
        tx_id: Uuid::now_v7(),
        ops: vec![protocol::Op::Insert {
            model: ModelKind::Issue,
            id: Uuid::now_v7(),
            fields: Fields::from([("title".to_string(), Value::Str(title.into()))]),
        }],
        client_ts: 1,
    }
}

/// A database of `ws` holding one synced issue and `unsent`, as another format left it.
fn left_by_another_format(ws: Uuid, cursor: Option<i64>, unsent: &[Transaction]) -> Db {
    let mut db = Db::new();
    db.insert("m:schema".into(), vec![0]);
    db.insert("m:workspace".into(), ws.as_bytes().to_vec());
    if let Some(c) = cursor {
        db.insert("m:cursor".into(), c.to_le_bytes().to_vec());
    }
    db.insert(format!("r:issue:{}", Uuid::now_v7()), vec![0xc1]);
    for t in unsent {
        let bytes = rmp_serde::to_vec_named(t).unwrap();
        db.insert(format!("o:{}", t.tx_id), bytes);
    }
    db
}

fn ids(txs: &[Transaction]) -> Vec<Uuid> {
    txs.iter().map(|t| t.tx_id).collect()
}

#[test]
fn a_format_change_keeps_unsent_changes_and_they_are_sent() {
    let ws = Uuid::now_v7();
    let unsent = [insert("one"), insert("two"), insert("three")];
    let mut db = left_by_another_format(ws, Some(42), &unsent);

    // Twice: the tab may be closed before it ever reaches the server.
    open(&mut db, ws);
    let st = open(&mut db, ws).expect("the unsent changes");
    assert!(st.rows.is_empty(), "synced rows are fetched again");
    assert_eq!(st.cursor, 0, "which asks for a bootstrap");
    assert_eq!(ids(&st.outbox), ids(&unsent));

    let mut core = sync_client::ClientCore::new(ws, Uuid::now_v7(), Uuid::now_v7());
    core.hydrate(st.rows, st.cursor, st.groups, st.outbox);
    core.install_bootstrap(50, vec![], vec![]);
    core.conn = sync_client::Conn::Live;
    let sent: Vec<Uuid> = core
        .poll_outgoing()
        .into_iter()
        .filter_map(|m| match m {
            protocol::ClientMsg::Tx(t) => Some(t.tx_id),
            _ => None,
        })
        .collect();
    assert_eq!(sent, ids(&unsent));
}

#[test]
fn another_workspace_never_gets_the_changes_and_they_wait_for_theirs() {
    let (ws, other) = (Uuid::now_v7(), Uuid::now_v7());
    let unsent = [insert("one"), insert("two")];
    let mut db = left_by_another_format(ws, Some(1), &unsent);

    let st = open(&mut db, other).expect("something is held");
    assert!(st.rows.is_empty() && st.outbox.is_empty());
    assert_eq!(st.held, 2, "kept, and said so");
    let entries: Vec<_> = db.clone().into_iter().collect();
    assert!(super::unsent(&entries), "so signing out keeps the database");

    let st = open(&mut db, ws).expect("back");
    assert_eq!((ids(&st.outbox), st.held), (ids(&unsent), 0));
}

#[test]
fn a_change_this_build_cannot_read_holds_it_and_those_made_after_it() {
    let ws = Uuid::now_v7();
    let unsent = [insert("one"), insert("two"), insert("three")];
    let mut db = left_by_another_format(ws, Some(1), &unsent);
    db.insert(format!("o:{}", unsent[1].tx_id), vec![0xc1]);

    // "three" may change what "two" created: sent without it, the server would drop it.
    for _ in 0..2 {
        let st = open(&mut db, ws).expect("restored");
        assert_eq!((ids(&st.outbox), st.held), (ids(&unsent[..1]), 2));
    }
    assert_eq!(
        db[&format!("h::{}", unsent[1].tx_id)],
        [0xc1],
        "byte for byte"
    );
}

#[test]
fn the_same_format_keeps_the_rows_and_the_cursor() {
    let ws = Uuid::now_v7();
    let mut db = Db::new();
    assert!(open(&mut db, ws).is_none(), "nothing was ever synced");
    db.insert("m:cursor".into(), 7i64.to_le_bytes().to_vec());
    let entries: Vec<_> = db.clone().into_iter().collect();
    assert!(!replaces(&entries, ws));
    assert!(replaces(&entries, Uuid::now_v7()));
    assert_eq!(open(&mut db, ws).expect("synced").cursor, 7);
    let entries: Vec<_> = db.into_iter().collect();
    assert!(
        prepare(&entries, ws).is_empty(),
        "an ordinary reopen writes nothing"
    );
}

#[test]
fn a_row_this_build_cannot_read_does_not_hide_the_unsent_changes() {
    for broken in ["r:issue:", "m:groups"] {
        let ws = Uuid::now_v7();
        let unsent = [insert("one"), insert("two")];
        let mut db = Db::new();
        open(&mut db, ws);
        db.insert("m:cursor".into(), 42i64.to_le_bytes().to_vec());
        db.insert(format!("l:issue:team_id:{}", Uuid::now_v7()), vec![]);
        let key = match broken {
            "m:groups" => broken.to_string(),
            row => format!("{row}{}", Uuid::now_v7()),
        };
        db.insert(key, vec![0xc1]);
        for t in &unsent {
            let bytes = rmp_serde::to_vec_named(t).unwrap();
            db.insert(format!("o:{}", t.tx_id), bytes);
        }

        let st = open(&mut db, ws).expect("the unsent changes");
        assert_eq!(ids(&st.outbox), ids(&unsent), "{broken}");
        assert!(st.rows.is_empty() && st.loaded_keys.is_empty() && st.groups.is_empty());
        assert_eq!(st.cursor, 0, "which asks for a bootstrap");
    }
}
