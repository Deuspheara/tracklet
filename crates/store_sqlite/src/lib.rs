//! SQLite local store: one file per (user, workspace), WAL, `synchronous=NORMAL`, owned by a
//! single dedicated thread that receives commands over a channel (nothing else touches the
//! connection, so the UI thread never blocks on IO).
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use model::*;
use protocol::Transaction;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::path::Path;
use sync_client::{CommentHit, LoadedState, LocalStore, LocalStoreError, PersistBatch};
use uuid::Uuid;

enum Cmd {
    Load(Sender<Result<Option<LoadedState>, LocalStoreError>>),
    Apply(PersistBatch, Option<Sender<Result<(), LocalStoreError>>>),
    MarkLoaded(Vec<(ModelKind, String, Uuid)>),
    SaveUi(Vec<u8>),
    LoadUi(Sender<Result<Option<Vec<u8>>, LocalStoreError>>),
    Search(String, usize, Sender<Result<Vec<Uuid>, LocalStoreError>>),
    SearchComments(
        String,
        usize,
        Sender<Result<Vec<CommentHit>, LocalStoreError>>,
    ),
    Shutdown(Sender<()>),
}

/// Handle to the persistence thread. Cheap to clone the sender side via `clone_handle`.
pub struct SqliteStore {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
}

fn err(e: impl std::fmt::Display) -> LocalStoreError {
    LocalStoreError(e.to_string())
}

fn table(m: ModelKind) -> String {
    format!("m_{}", m.name())
}

const SCHEMA_META: &str = "CREATE TABLE IF NOT EXISTS _meta (key TEXT PRIMARY KEY, value BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS outbox (seq INTEGER PRIMARY KEY AUTOINCREMENT, tx_id BLOB UNIQUE NOT NULL, tx BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS outbox_held (seq INTEGER PRIMARY KEY AUTOINCREMENT, workspace BLOB, tx_id BLOB UNIQUE NOT NULL, tx BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS loaded_keys (model TEXT NOT NULL, field TEXT NOT NULL, value BLOB NOT NULL, PRIMARY KEY (model, field, value));
CREATE TABLE IF NOT EXISTS ui_snapshot (key TEXT PRIMARY KEY, value BLOB NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS issue_fts USING fts5(title, body, id UNINDEXED, tokenize = 'unicode61 remove_diacritics 2');
CREATE VIRTUAL TABLE IF NOT EXISTS comment_fts USING fts5(body, issue UNINDEXED, id UNINDEXED, tokenize = 'unicode61 remove_diacritics 2');";

fn create_tables(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(SCHEMA_META)?;
    for m in ModelKind::ALL {
        c.execute_batch(&format!("CREATE TABLE IF NOT EXISTS {} (id BLOB PRIMARY KEY, fields BLOB NOT NULL, groups BLOB NOT NULL);", table(*m)))?;
    }
    Ok(())
}

/// Forget everything the server can send again. The unsent changes are not part of that.
fn wipe(c: &Connection) -> rusqlite::Result<()> {
    for m in ModelKind::ALL {
        c.execute_batch(&format!("DROP TABLE IF EXISTS {};", table(*m)))?;
    }
    c.execute_batch("DROP TABLE IF EXISTS _meta; DROP TABLE IF EXISTS loaded_keys; DROP TABLE IF EXISTS issue_fts; DROP TABLE IF EXISTS comment_fts;")?;
    create_tables(c)
}

fn meta_get(c: &Connection, k: &str) -> rusqlite::Result<Option<Vec<u8>>> {
    c.query_row("SELECT value FROM _meta WHERE key = ?1", [k], |r| r.get(0))
        .optional()
}
fn meta_set(c: &Connection, k: &str, v: &[u8]) -> rusqlite::Result<()> {
    c.execute("INSERT INTO _meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![k, v])?;
    Ok(())
}

/// Make the database fit this build and `workspace` without losing a change never sent, in one
/// transaction:
/// - another schema keeps the unsent changes and forgets the synced rows;
/// - another workspace's changes are held aside until that workspace opens the file again;
/// - a change this build cannot read, and every later one, is held aside for good, byte for byte.
fn prepare(c: &mut Connection, workspace: Uuid) -> Result<(), LocalStoreError> {
    // Immediate: it reads then writes, and a deferred one fails at once if another writer holds
    // the file.
    let tx = c
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let want = SCHEMA_HASH.to_le_bytes();
    let same_schema = meta_get(&tx, "schema_hash")
        .map_err(err)?
        .is_some_and(|h| h == want);
    let stored = meta_get(&tx, "workspace_id").map_err(err)?;
    let other = stored.filter(|w| w != workspace.as_bytes());
    if let Some(theirs) = &other {
        tx.execute("INSERT OR REPLACE INTO outbox_held (workspace, tx_id, tx) SELECT ?1, tx_id, tx FROM outbox ORDER BY seq", [theirs]).map_err(err)?;
        tx.execute_batch("DELETE FROM outbox; DELETE FROM ui_snapshot;")
            .map_err(err)?;
    }
    if !same_schema || other.is_some() {
        wipe(&tx).map_err(err)?;
        meta_set(&tx, "schema_hash", &want).map_err(err)?;
        meta_set(
            &tx,
            "protocol_version",
            &protocol::PROTOCOL_VERSION.to_le_bytes(),
        )
        .map_err(err)?;
    }
    meta_set(&tx, "workspace_id", workspace.as_bytes()).map_err(err)?;
    let mine = [workspace.as_bytes().as_slice()];
    tx.execute("INSERT OR IGNORE INTO outbox (tx_id, tx) SELECT tx_id, tx FROM outbox_held WHERE workspace = ?1 ORDER BY seq", mine).map_err(err)?;
    tx.execute("DELETE FROM outbox_held WHERE workspace = ?1", mine)
        .map_err(err)?;
    // A later change may build on one this build cannot read (rename what it created), and the
    // server drops an update to a missing row as if it had won: hold it and all that follow.
    let first_unreadable = {
        let mut st = tx
            .prepare("SELECT seq, tx FROM outbox ORDER BY seq")
            .map_err(err)?;
        let mut rows = st.query([]).map_err(err)?;
        loop {
            let Some(r) = rows.next().map_err(err)? else {
                break None;
            };
            if dec::<Transaction>(&r.get::<_, Vec<u8>>(1).map_err(err)?).is_err() {
                break Some(r.get::<_, i64>(0).map_err(err)?);
            }
        }
    };
    // No workspace: never put back by itself, as it would then replay after newer changes.
    if let Some(from) = first_unreadable {
        tx.execute("INSERT OR REPLACE INTO outbox_held (workspace, tx_id, tx) SELECT NULL, tx_id, tx FROM outbox WHERE seq >= ?1 ORDER BY seq", [from]).map_err(err)?;
        tx.execute("DELETE FROM outbox WHERE seq >= ?1", [from])
            .map_err(err)?;
    }
    tx.commit().map_err(err)
}

fn enc<T: serde::Serialize>(v: &T) -> Result<Vec<u8>, LocalStoreError> {
    rmp_serde::to_vec_named(v).map_err(err)
}
fn dec<T: serde::de::DeserializeOwned>(b: &[u8]) -> Result<T, LocalStoreError> {
    rmp_serde::from_slice(b).map_err(err)
}

fn fts_rowid(id: Uuid) -> i64 {
    (id.as_u128() as i64) ^ ((id.as_u128() >> 64) as i64)
}

fn index_issue(c: &Connection, row: &Row) -> rusqlite::Result<()> {
    // rowid-addressed so replacement is O(log n) (deleting by the UNINDEXED id column scans the table)
    let rid = fts_rowid(row.id);
    c.prepare_cached("DELETE FROM issue_fts WHERE rowid = ?1")?
        .execute([rid])?;
    let body = match row.get("description") {
        Some(Value::Bytes(b)) if !b.is_empty() => richtext::to_plain(b),
        _ => String::new(),
    };
    c.prepare_cached("INSERT INTO issue_fts (rowid, title, body, id) VALUES (?1, ?2, ?3, ?4)")?
        .execute(params![
            rid,
            row.str("title"),
            body,
            row.id.as_bytes().as_slice()
        ])?;
    Ok(())
}

fn index_comment(c: &Connection, row: &Row) -> rusqlite::Result<()> {
    unindex(c, "comment_fts", row.id)?;
    let body = match row.get("body") {
        Some(Value::Bytes(b)) if !b.is_empty() => richtext::to_plain(b),
        _ => return Ok(()),
    };
    let issue = row.id_field("issue_id").unwrap_or_default();
    c.prepare_cached("INSERT INTO comment_fts (rowid, body, issue, id) VALUES (?1, ?2, ?3, ?4)")?
        .execute(params![
            fts_rowid(row.id),
            body,
            issue.as_bytes().as_slice(),
            row.id.as_bytes().as_slice()
        ])?;
    Ok(())
}

fn unindex(c: &Connection, index: &str, id: Uuid) -> rusqlite::Result<()> {
    c.prepare_cached(&format!("DELETE FROM {index} WHERE rowid = ?1"))?
        .execute([fts_rowid(id)])?;
    Ok(())
}

fn apply(c: &mut Connection, b: &PersistBatch) -> Result<(), LocalStoreError> {
    let tx = c.transaction().map_err(err)?;
    if b.replace_all {
        for m in ModelKind::ALL {
            tx.execute(&format!("DELETE FROM {}", table(*m)), [])
                .map_err(err)?;
        }
        tx.execute("DELETE FROM issue_fts", []).map_err(err)?;
        tx.execute("DELETE FROM comment_fts", []).map_err(err)?;
        tx.execute("DELETE FROM loaded_keys", []).map_err(err)?;
    }
    for ((model, id), row) in &b.rows {
        match row {
            Some(r) => {
                tx.execute(&format!("INSERT INTO {} (id, fields, groups) VALUES (?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET fields = excluded.fields, groups = excluded.groups", table(*model)), params![id.as_bytes().as_slice(), enc(&r.fields)?, enc(&r.groups)?]).map_err(err)?;
                match model {
                    ModelKind::Issue => index_issue(&tx, r).map_err(err)?,
                    ModelKind::Comment => index_comment(&tx, r).map_err(err)?,
                    _ => {}
                }
            }
            None => {
                tx.execute(
                    &format!("DELETE FROM {} WHERE id = ?1", table(*model)),
                    [id.as_bytes().as_slice()],
                )
                .map_err(err)?;
                match model {
                    ModelKind::Issue => unindex(&tx, "issue_fts", *id).map_err(err)?,
                    ModelKind::Comment => unindex(&tx, "comment_fts", *id).map_err(err)?,
                    _ => {}
                }
            }
        }
    }
    for t in &b.outbox_put {
        tx.execute("INSERT INTO outbox (tx_id, tx) VALUES (?1, ?2) ON CONFLICT(tx_id) DO UPDATE SET tx = excluded.tx", params![t.tx_id.as_bytes().as_slice(), enc(t)?]).map_err(err)?;
    }
    for id in &b.outbox_del {
        tx.execute(
            "DELETE FROM outbox WHERE tx_id = ?1",
            [id.as_bytes().as_slice()],
        )
        .map_err(err)?;
    }
    // The cursor is written in the same transaction as the rows it covers.
    if let Some(cur) = b.cursor {
        meta_set(&tx, "last_sync_id", &cur.to_le_bytes()).map_err(err)?;
    }
    if let Some(g) = &b.groups {
        meta_set(&tx, "sync_groups", &enc(g)?).map_err(err)?;
    }
    tx.commit().map_err(err)
}

fn load(c: &Connection) -> Result<Option<LoadedState>, LocalStoreError> {
    let cursor = meta_get(c, "last_sync_id").map_err(err)?;
    let held: i64 = c
        .query_row("SELECT count(*) FROM outbox_held", [], |r| r.get(0))
        .map_err(err)?;
    let unsent: bool = c
        .query_row("SELECT EXISTS (SELECT 1 FROM outbox)", [], |r| r.get(0))
        .map_err(err)?;
    if cursor.is_none() && !unsent && held == 0 {
        return Ok(None);
    }
    // Synced data this build cannot read must not hide the unsent changes: it is left out, and the
    // missing cursor asks for a bootstrap, which replaces it.
    let synced = load_synced(c)
        .inspect_err(|e| eprintln!("stored data unreadable, fetching it again: {e}"))
        .ok();
    let readable = synced.is_some();
    let (cursor, groups, rows) = synced.unwrap_or_default();
    let mut st = c
        .prepare("SELECT tx FROM outbox ORDER BY seq")
        .map_err(err)?;
    let outbox = st
        .query_map([], |r| r.get::<_, Vec<u8>>(0))
        .map_err(err)?
        .map(|b| dec::<Transaction>(&b.map_err(err)?))
        .collect::<Result<Vec<_>, _>>()?;
    let mut st = c
        .prepare("SELECT model, field, value FROM loaded_keys")
        .map_err(err)?;
    let loaded_keys = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })
        .map_err(err)?
        .filter_map(|x| x.ok())
        .filter(|_| readable)
        .filter_map(|(m, f, v)| Some((ModelKind::from_name(&m)?, f, Uuid::from_slice(&v).ok()?)))
        .collect();
    let workspace_id = meta_get(c, "workspace_id")
        .map_err(err)?
        .and_then(|b| Uuid::from_slice(&b).ok());
    Ok(Some(LoadedState {
        rows,
        cursor,
        groups,
        outbox,
        loaded_keys,
        workspace_id,
        held: held as usize,
    }))
}

/// What the server can send again: cursor, groups and rows.
fn load_synced(c: &Connection) -> Result<(i64, Vec<Uuid>, Vec<Row>), LocalStoreError> {
    // No cursor (nothing synced yet) asks for a bootstrap; the changes are replayed over it.
    let cursor = match meta_get(c, "last_sync_id").map_err(err)? {
        Some(b) => i64::from_le_bytes(b.try_into().map_err(|_| err("bad cursor"))?),
        None => 0,
    };
    let groups: Vec<Uuid> = meta_get(c, "sync_groups")
        .map_err(err)?
        .map(|b| dec(&b))
        .transpose()?
        .unwrap_or_default();
    let mut rows = vec![];
    for m in ModelKind::ALL {
        let mut st = c
            .prepare(&format!("SELECT id, fields, groups FROM {}", table(*m)))
            .map_err(err)?;
        let it = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, Vec<u8>>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(err)?;
        for x in it {
            let (id, f, g) = x.map_err(err)?;
            rows.push(Row {
                model: *m,
                id: Uuid::from_slice(&id).map_err(err)?,
                fields: dec(&f)?,
                groups: dec(&g)?,
            });
        }
    }
    Ok((cursor, groups, rows))
}

/// Prefix-match every word: "fix log" finds "Fix login".
fn fts_query(q: &str) -> String {
    q.split_whitespace()
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" ")
}

fn search_comments(
    c: &Connection,
    q: &str,
    limit: usize,
) -> Result<Vec<CommentHit>, LocalStoreError> {
    let fts = fts_query(q);
    if fts.is_empty() {
        return Ok(vec![]);
    }
    let mut st = c
        .prepare_cached(
            "SELECT issue, id, snippet(comment_fts, 0, '', '', '…', 12) FROM comment_fts
             WHERE comment_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )
        .map_err(err)?;
    let hits = st
        .query_map(params![fts, limit as i64], |r| {
            Ok((
                r.get::<_, Vec<u8>>(0)?,
                r.get::<_, Vec<u8>>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(err)?
        .filter_map(|x| x.ok())
        .filter_map(|(issue, comment, snippet)| {
            Some(CommentHit {
                issue: Uuid::from_slice(&issue).ok()?,
                comment: Uuid::from_slice(&comment).ok()?,
                snippet: snippet.split_whitespace().collect::<Vec<_>>().join(" "),
            })
        })
        .collect();
    Ok(hits)
}

fn search(c: &Connection, q: &str, limit: usize) -> Result<Vec<Uuid>, LocalStoreError> {
    let fts = fts_query(q);
    if fts.is_empty() {
        return Ok(vec![]);
    }
    let mut st = c
        .prepare("SELECT id FROM issue_fts WHERE issue_fts MATCH ?1 ORDER BY rank LIMIT ?2")
        .map_err(err)?;
    let ids = st
        .query_map(params![fts, limit as i64], |r| r.get::<_, Vec<u8>>(0))
        .map_err(err)?
        .filter_map(|x| x.ok())
        .filter_map(|b| Uuid::from_slice(&b).ok())
        .collect();
    Ok(ids)
}

fn thread_main(
    path: std::path::PathBuf,
    workspace: Uuid,
    rx: Receiver<Cmd>,
    ready: Sender<Result<(), LocalStoreError>>,
) {
    let open = || -> Result<Connection, LocalStoreError> {
        let mut c = Connection::open(&path).map_err(err)?;
        c.pragma_update(None, "journal_mode", "WAL").map_err(err)?;
        c.pragma_update(None, "synchronous", "NORMAL")
            .map_err(err)?;
        c.pragma_update(None, "temp_store", "MEMORY").map_err(err)?;
        c.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(err)?;
        create_tables(&c).map_err(err)?;
        prepare(&mut c, workspace)?;
        Ok(c)
    };
    let mut conn = match open() {
        Ok(c) => {
            let _ = ready.send(Ok(()));
            c
        }
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Load(r) => {
                let _ = r.send(load(&conn));
            }
            Cmd::Apply(b, r) => {
                let res = apply(&mut conn, &b);
                if let Err(e) = &res {
                    eprintln!("sqlite apply failed: {e}");
                }
                if let Some(r) = r {
                    let _ = r.send(res);
                }
            }
            Cmd::MarkLoaded(keys) => {
                for (m, f, v) in keys {
                    let _ = conn.execute("INSERT OR IGNORE INTO loaded_keys (model, field, value) VALUES (?1, ?2, ?3)", params![m.name(), f, v.as_bytes().as_slice()]);
                }
            }
            Cmd::SaveUi(b) => {
                let _ = conn.execute("INSERT INTO ui_snapshot (key, value) VALUES ('main', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [b]);
            }
            Cmd::LoadUi(r) => {
                let _ = r.send(
                    conn.query_row(
                        "SELECT value FROM ui_snapshot WHERE key = 'main'",
                        [],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(err),
                );
            }
            Cmd::SearchComments(q, n, r) => {
                let _ = r.send(search_comments(&conn, &q, n));
            }
            Cmd::Search(q, n, r) => {
                let _ = r.send(search(&conn, &q, n));
            }
            Cmd::Shutdown(r) => {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                let _ = r.send(());
                return;
            }
        }
    }
}

impl SqliteStore {
    pub fn open(path: impl AsRef<Path>, workspace: Uuid) -> Result<SqliteStore, LocalStoreError> {
        let (tx, rx) = unbounded();
        let (ready_tx, ready_rx) = bounded(1);
        let path = path.as_ref().to_path_buf();
        let join = std::thread::Builder::new()
            .name("sqlite-store".into())
            .spawn(move || thread_main(path, workspace, rx, ready_tx))
            .map_err(err)?;
        ready_rx.recv().map_err(err)??;
        Ok(SqliteStore {
            tx,
            join: Some(join),
        })
    }

    /// Fire-and-forget write (the normal path: persistence is asynchronous and batched).
    pub fn apply_async(&self, batch: PersistBatch) {
        let _ = self.tx.send(Cmd::Apply(batch, None));
    }

    /// Write and wait (tests, shutdown).
    pub fn apply_sync(&self, batch: PersistBatch) -> Result<(), LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx.send(Cmd::Apply(batch, Some(r))).map_err(err)?;
        rx.recv().map_err(err)?
    }

    pub fn sender_handle(&self) -> SqliteHandle {
        SqliteHandle {
            tx: self.tx.clone(),
        }
    }

    pub fn close(mut self) {
        let (r, rx) = bounded(1);
        if self.tx.send(Cmd::Shutdown(r)).is_ok() {
            let _ = rx.recv();
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl SqliteStore {
    /// Another handle to the same persistence thread (e.g. the UI keeps one for search and the
    /// UI snapshot while the sync runtime owns another for writes).
    pub fn handle(&self) -> SqliteHandle {
        SqliteHandle {
            tx: self.tx.clone(),
        }
    }
}

/// A cloneable, `Send` handle for fire-and-forget writes from other threads.
#[derive(Clone)]
pub struct SqliteHandle {
    tx: Sender<Cmd>,
}
impl LocalStore for SqliteHandle {
    fn load(&mut self) -> Result<Option<LoadedState>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx.send(Cmd::Load(r)).map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn apply(&mut self, batch: PersistBatch) -> Result<(), LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx.send(Cmd::Apply(batch, Some(r))).map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn mark_loaded(&mut self, keys: Vec<(ModelKind, String, Uuid)>) -> Result<(), LocalStoreError> {
        self.tx.send(Cmd::MarkLoaded(keys)).map_err(err)
    }
    fn save_ui_snapshot(&mut self, bytes: Vec<u8>) -> Result<(), LocalStoreError> {
        self.tx.send(Cmd::SaveUi(bytes)).map_err(err)
    }
    fn load_ui_snapshot(&mut self) -> Result<Option<Vec<u8>>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx.send(Cmd::LoadUi(r)).map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn search_comments(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<CommentHit>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx
            .send(Cmd::SearchComments(query.to_string(), limit, r))
            .map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn search(&mut self, query: &str, limit: usize) -> Result<Vec<Uuid>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx
            .send(Cmd::Search(query.to_string(), limit, r))
            .map_err(err)?;
        rx.recv().map_err(err)?
    }
}

impl SqliteHandle {
    pub fn apply_async(&self, batch: PersistBatch) {
        let _ = self.tx.send(Cmd::Apply(batch, None));
    }
    pub fn save_ui_snapshot(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(Cmd::SaveUi(bytes));
    }
}

impl LocalStore for SqliteStore {
    fn load(&mut self) -> Result<Option<LoadedState>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx.send(Cmd::Load(r)).map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn apply(&mut self, batch: PersistBatch) -> Result<(), LocalStoreError> {
        self.apply_sync(batch)
    }
    fn mark_loaded(&mut self, keys: Vec<(ModelKind, String, Uuid)>) -> Result<(), LocalStoreError> {
        self.tx.send(Cmd::MarkLoaded(keys)).map_err(err)
    }
    fn save_ui_snapshot(&mut self, bytes: Vec<u8>) -> Result<(), LocalStoreError> {
        self.tx.send(Cmd::SaveUi(bytes)).map_err(err)
    }
    fn load_ui_snapshot(&mut self) -> Result<Option<Vec<u8>>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx.send(Cmd::LoadUi(r)).map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn search_comments(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<CommentHit>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx
            .send(Cmd::SearchComments(query.to_string(), limit, r))
            .map_err(err)?;
        rx.recv().map_err(err)?
    }
    fn search(&mut self, query: &str, limit: usize) -> Result<Vec<Uuid>, LocalStoreError> {
        let (r, rx) = bounded(1);
        self.tx
            .send(Cmd::Search(query.to_string(), limit, r))
            .map_err(err)?;
        rx.recv().map_err(err)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::Op;

    fn issue(title: &str) -> Row {
        let id = Uuid::now_v7();
        let team = Uuid::from_u128(1);
        let f = Issue {
            id,
            team_id: team,
            number: 1,
            title: title.into(),
            description: LoroBytes(richtext::from_plain("the quick brown fox")),
            state_id: Uuid::nil(),
            priority: 1,
            assignee_id: None,
            delegate_agent_id: None,
            label_ids: vec![],
            estimate: None,
            due_date: None,
            parent_id: None,
            project_id: None,
            cycle_id: None,
            sort_key: "a0".into(),
            creator_id: Uuid::nil(),
            created_at: 0,
            archived_at: None,
        }
        .to_fields();
        let mut r = Row::new(ModelKind::Issue, id, f);
        r.groups = vec![team];
        r
    }

    #[test]
    fn roundtrip_search_outbox_and_schema_wipe() {
        let dir = std::env::temp_dir().join(format!("tracklet-test-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        let ws = Uuid::now_v7();
        let mut s = SqliteStore::open(&path, ws).unwrap();
        assert!(s.load().unwrap().is_none(), "empty database");
        let (a, b) = (issue("Fix login redirect"), issue("Write docs"));
        let tx = Transaction {
            tx_id: Uuid::now_v7(),
            ops: vec![Op::Delete {
                model: ModelKind::Issue,
                id: b.id,
            }],
            client_ts: 1,
        };
        let mut batch = PersistBatch {
            cursor: Some(42),
            groups: Some(vec![Uuid::from_u128(1)]),
            ..Default::default()
        };
        batch.rows.insert((a.model, a.id), Some(a.clone()));
        batch.rows.insert((b.model, b.id), Some(b.clone()));
        batch.outbox_put.push(tx.clone());
        s.apply(batch).unwrap();
        assert_eq!(s.search("fix log", 10).unwrap(), vec![a.id]);
        assert_eq!(
            s.search("brown", 10).unwrap().len(),
            2,
            "description is indexed"
        );
        s.close();

        let mut s = SqliteStore::open(&path, ws).unwrap();
        let st = s.load().unwrap().expect("restored");
        assert_eq!((st.cursor, st.rows.len(), st.outbox.len()), (42, 2, 1));
        assert_eq!(st.outbox[0].tx_id, tx.tx_id);
        let mut del = PersistBatch::default();
        del.rows.insert((a.model, a.id), None);
        del.outbox_del.push(tx.tx_id);
        del.cursor = Some(43);
        s.apply(del).unwrap();
        assert!(s.search("fix", 10).unwrap().is_empty());
        s.save_ui_snapshot(vec![1, 2, 3]).unwrap();
        assert_eq!(s.load_ui_snapshot().unwrap(), Some(vec![1, 2, 3]));
        s.close();

        // another workspace's database file is wiped, never mixed
        let s = SqliteStore::open(&path, Uuid::now_v7()).unwrap();
        let mut s = s;
        assert!(s.load().unwrap().is_none());
        s.close();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn comments_are_searched_by_their_words_and_forgotten_when_deleted() {
        let dir = std::env::temp_dir().join(format!("tracklet-test-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = SqliteStore::open(dir.join("db.sqlite"), Uuid::now_v7()).unwrap();
        let (id, issue) = (Uuid::now_v7(), Uuid::now_v7());
        let mut f = Fields::new();
        f.insert("issue_id".into(), Value::Id(issue));
        let words =
            "The outbox is replayed before the handshake completes, every time we reconnect";
        f.insert("body".into(), Value::Bytes(richtext::from_plain(words)));
        let mut batch = PersistBatch::default();
        batch.rows.insert(
            (ModelKind::Comment, id),
            Some(Row::new(ModelKind::Comment, id, f)),
        );
        s.apply(batch).unwrap();
        let hits = s.search_comments("handsh outbox", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].issue, hits[0].comment), (issue, id));
        assert!(hits[0].snippet.contains("handshake"), "{}", hits[0].snippet);
        assert!(s.search("handshake", 10).unwrap().is_empty());
        let mut del = PersistBatch::default();
        del.rows.insert((ModelKind::Comment, id), None);
        s.apply(del).unwrap();
        assert!(s.search_comments("handshake", 10).unwrap().is_empty());
        s.close();
        std::fs::remove_dir_all(dir).ok();
    }

    fn rename(title: &str) -> Transaction {
        Transaction {
            tx_id: Uuid::now_v7(),
            ops: vec![Op::Insert {
                model: ModelKind::Issue,
                id: Uuid::now_v7(),
                fields: Fields::from([("title".to_string(), Value::Str(title.into()))]),
            }],
            client_ts: 1,
        }
    }

    /// A database of `ws` holding one synced issue and `unsent`, as another format left it.
    fn left_by_another_format(path: &Path, ws: Uuid, cursor: Option<i64>, unsent: &[Transaction]) {
        let mut s = SqliteStore::open(path, ws).unwrap();
        let mut batch = PersistBatch {
            cursor,
            outbox_put: unsent.to_vec(),
            ..Default::default()
        };
        let row = issue("Already on the server");
        batch.rows.insert((row.model, row.id), Some(row));
        s.apply(batch).unwrap();
        s.close();
        Connection::open(path)
            .unwrap()
            .execute(
                "UPDATE _meta SET value = x'00' WHERE key = 'schema_hash'",
                [],
            )
            .unwrap();
    }

    fn temp() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tracklet-test-{}", Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ids(txs: &[Transaction]) -> Vec<Uuid> {
        txs.iter().map(|t| t.tx_id).collect()
    }

    #[test]
    fn a_format_change_keeps_unsent_changes_and_they_are_sent() {
        let dir = temp();
        let (path, ws) = (dir.join("db.sqlite"), Uuid::now_v7());
        let unsent = [rename("one"), rename("two"), rename("three")];
        left_by_another_format(&path, ws, Some(42), &unsent);

        // Twice: the app may be quit before it ever reaches the server.
        SqliteStore::open(&path, ws).unwrap().close();
        let mut s = SqliteStore::open(&path, ws).unwrap();
        let st = s.load().unwrap().expect("the unsent changes");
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
        s.apply(core.take_persist()).unwrap();
        assert_eq!(ids(&s.load().unwrap().unwrap().outbox), ids(&unsent));
        s.close();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn another_workspace_never_gets_the_changes_and_they_wait_for_theirs() {
        let dir = temp();
        let (path, ws) = (dir.join("db.sqlite"), Uuid::now_v7());
        let unsent = [rename("one"), rename("two")];
        left_by_another_format(&path, ws, Some(1), &unsent);

        let other = Uuid::now_v7();
        let mut s = SqliteStore::open(&path, other).unwrap();
        let st = s.load().unwrap().expect("something is held");
        assert!(st.rows.is_empty() && st.outbox.is_empty());
        assert_eq!(st.held, 2, "kept, and said so");
        s.close();

        let mut s = SqliteStore::open(&path, ws).unwrap();
        let st = s.load().unwrap().expect("back");
        assert_eq!((ids(&st.outbox), st.held), (ids(&unsent), 0));
        s.close();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_change_this_build_cannot_read_holds_it_and_those_made_after_it() {
        let dir = temp();
        let (path, ws) = (dir.join("db.sqlite"), Uuid::now_v7());
        let unsent = [rename("one"), rename("two"), rename("three")];
        left_by_another_format(&path, ws, Some(1), &unsent);
        Connection::open(&path)
            .unwrap()
            .execute(
                "UPDATE outbox SET tx = x'c1' WHERE tx_id = ?1",
                [unsent[1].tx_id.as_bytes().as_slice()],
            )
            .unwrap();

        // "three" may change what "two" created: sent without it, the server would drop it.
        for _ in 0..2 {
            let mut s = SqliteStore::open(&path, ws).unwrap();
            let st = s.load().unwrap().expect("restored");
            assert_eq!((ids(&st.outbox), st.held), (ids(&unsent[..1]), 2));
            s.close();
        }
        let kept: Vec<u8> = Connection::open(&path)
            .unwrap()
            .query_row(
                "SELECT tx FROM outbox_held WHERE tx_id = ?1",
                [unsent[1].tx_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(kept, [0xc1], "byte for byte");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_row_this_build_cannot_read_does_not_hide_the_unsent_changes() {
        for broken in ["fields", "groups"] {
            let dir = temp();
            let (path, ws) = (dir.join("db.sqlite"), Uuid::now_v7());
            let unsent = [rename("one"), rename("two")];
            let mut s = SqliteStore::open(&path, ws).unwrap();
            let mut batch = PersistBatch {
                cursor: Some(42),
                outbox_put: unsent.to_vec(),
                ..Default::default()
            };
            let row = issue("Already on the server");
            batch.rows.insert((row.model, row.id), Some(row));
            s.apply(batch).unwrap();
            s.close();
            let sql = format!("UPDATE {} SET {broken} = x'c1'", table(ModelKind::Issue));
            Connection::open(&path).unwrap().execute(&sql, []).unwrap();

            let mut s = SqliteStore::open(&path, ws).unwrap();
            let st = s.load().expect("still loads").expect("the unsent changes");
            assert_eq!(ids(&st.outbox), ids(&unsent));
            assert!(st.rows.is_empty() && st.loaded_keys.is_empty());
            assert_eq!(st.cursor, 0, "which asks for a bootstrap");
            s.close();
            std::fs::remove_dir_all(dir).ok();
        }
    }
}
