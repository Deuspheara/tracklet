//! `WebStore`: everything is read into memory when the database opens (the `LocalStore` interface
//! is synchronous), and writes are queued to a task that commits them in order.
//!
//! Keys are listed in `stored`; `o:<tx id>` ids are time-ordered, so key order is send order.
//!
//! Tabs: every write is first applied to a copy of the synced data in memory (`Mirror`). Only the
//! tab holding the lock commits it; a tab that gets the lock later writes its whole copy, which is
//! at the cursor it stores.
//! Entry points: `WebStore::open`, `delete_database`, `has_unsent`.
use crate::idb::{self, KV, err};
use crate::lock;
use crate::stored::{self, Change, Mem, index};
use futures::StreamExt;
use futures::channel::{mpsc, oneshot};
use model::*;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::sync::Arc;
use sync_client::{CommentHit, LoadedState, LocalStore, LocalStoreError, PersistBatch};
use uuid::Uuid;
use wasm_bindgen::JsValue;
use web_sys::{IdbDatabase, IdbObjectStore, IdbTransactionMode};

enum Write {
    Batch(Box<PersistBatch>),
    Loaded(Vec<(ModelKind, String, Uuid)>),
    Ui(Vec<u8>),
    /// This tab now holds the lock.
    Lead,
    Close,
}

/// The synced data as this tab has it, in stored form.
#[derive(Default)]
struct Mirror(BTreeMap<String, Vec<u8>>);

impl Mirror {
    fn is_synced(key: &str) -> bool {
        key.starts_with("r:") || key.starts_with("l:") || key == "m:cursor" || key == "m:groups"
    }

    fn apply(&mut self, change: &Change) {
        match change {
            Change::Put(k, v) if Self::is_synced(k) => {
                self.0.insert(k.clone(), v.clone());
            }
            Change::Put(..) => {}
            Change::Delete(k) => {
                self.0.remove(k);
            }
            Change::Clear(prefix) => self.0.retain(|k, _| !k.starts_with(&format!("{prefix}:"))),
        }
    }

    /// Replace what the database holds with this copy.
    fn rewrite(&self) -> Vec<Change> {
        [Change::Clear('r'), Change::Clear('l')]
            .into_iter()
            .chain(
                self.0
                    .iter()
                    .map(|(k, v)| Change::Put(k.clone(), v.clone())),
            )
            .collect()
    }
}

/// A cloneable handle to an open database: queued writes and in-memory reads.
#[derive(Clone)]
pub struct WebHandle {
    tx: mpsc::UnboundedSender<Write>,
    mem: Arc<Mutex<Mem>>,
}

/// An open database. Dropping it leaves queued writes to finish.
pub struct WebStore {
    handle: WebHandle,
}

fn fail(e: impl std::fmt::Display) -> LocalStoreError {
    LocalStoreError(e.to_string())
}

fn put(store: &IdbObjectStore, key: &str, value: &[u8]) -> Result<(), String> {
    store
        .put_with_key(&js_sys::Uint8Array::from(value), &JsValue::from_str(key))
        .map(|_| ())
        .map_err(err)
}

fn delete_key(store: &IdbObjectStore, key: &str) -> Result<(), String> {
    store
        .delete(&JsValue::from_str(key))
        .map(|_| ())
        .map_err(err)
}

/// Delete every key starting with `<prefix>:`.
fn delete_prefix(store: &IdbObjectStore, prefix: char) -> Result<(), String> {
    // ';' follows ':' in key order.
    let range = web_sys::IdbKeyRange::bound(
        &JsValue::from_str(&format!("{prefix}:")),
        &JsValue::from_str(&format!("{prefix};")),
    )
    .map_err(err)?;
    store.delete(&range).map(|_| ()).map_err(err)
}

fn enc<T: serde::Serialize>(v: &T) -> Result<Vec<u8>, String> {
    rmp_serde::to_vec_named(v).map_err(|e| e.to_string())
}

fn changes(write: &Write) -> Result<Vec<Change>, String> {
    let mut out = vec![];
    match write {
        Write::Batch(b) => {
            if b.replace_all {
                out.extend([Change::Clear('r'), Change::Clear('l')]);
            }
            for ((model, id), row) in &b.rows {
                let key = format!("r:{}:{id}", model.name());
                out.push(match row {
                    Some(r) => Change::Put(key, enc(&(&r.fields, &r.groups))?),
                    None => Change::Delete(key),
                });
            }
            for t in &b.outbox_put {
                out.push(Change::Put(format!("o:{}", t.tx_id), enc(t)?));
            }
            for id in &b.outbox_del {
                out.push(Change::Delete(format!("o:{id}")));
            }
            if let Some(cursor) = b.cursor {
                out.push(Change::Put(
                    "m:cursor".into(),
                    cursor.to_le_bytes().to_vec(),
                ));
            }
            if let Some(groups) = &b.groups {
                out.push(Change::Put("m:groups".into(), enc(groups)?));
            }
        }
        Write::Loaded(keys) => {
            for (m, f, v) in keys {
                out.push(Change::Put(format!("l:{}:{f}:{v}", m.name()), vec![]));
            }
        }
        Write::Ui(bytes) => out.push(Change::Put("u:main".into(), bytes.clone())),
        Write::Lead | Write::Close => {}
    }
    Ok(out)
}

fn request(store: &IdbObjectStore, change: &Change) -> Result<(), String> {
    match change {
        Change::Put(key, value) => put(store, key, value),
        Change::Delete(key) => delete_key(store, key),
        Change::Clear(prefix) => delete_prefix(store, *prefix),
    }
}

async fn commit(db: &IdbDatabase, changes: &[Change]) -> Result<(), String> {
    if changes.is_empty() {
        return Ok(());
    }
    let tx = db
        .transaction_with_str_and_mode(KV, IdbTransactionMode::Readwrite)
        .map_err(err)?;
    let store = tx.object_store(KV).map_err(err)?;
    if let Err(e) = changes.iter().try_for_each(|c| request(&store, c)) {
        let _ = tx.abort();
        return Err(e);
    }
    idb::done(&tx).await
}

fn report(message: String) {
    web_sys::console::error_1(&JsValue::from_str(&format!("local store: {message}")));
}

async fn writer(
    db: IdbDatabase,
    mut mirror: Mirror,
    mut rx: mpsc::UnboundedReceiver<Write>,
    lock: lock::Lock,
) {
    let mut leading = false;
    // Whether synced changes went by while another tab was writing.
    let mut behind = false;
    while let Some(write) = rx.next().await {
        let mut todo = match &write {
            Write::Close => break,
            Write::Lead => {
                leading = true;
                if behind { mirror.rewrite() } else { vec![] }
            }
            write => match changes(write) {
                Ok(changes) => {
                    changes.iter().for_each(|c| mirror.apply(c));
                    changes
                }
                Err(e) => {
                    report(e);
                    continue;
                }
            },
        };
        if !leading {
            behind |= todo.iter().any(|c| !c.is_outbox());
            todo.retain(Change::is_outbox);
        }
        if let Err(e) = commit(&db, &todo).await {
            report(e);
        }
    }
    lock.release();
    db.close();
}

/// The database `name`, made to fit this build and `workspace`, and what it then holds.
async fn prepared(
    name: &str,
    workspace: Uuid,
) -> Result<(IdbDatabase, Vec<(String, Vec<u8>)>), String> {
    let mut db = idb::open(name).await?;
    let meta = idb::read(&db, &["m:schema", "m:workspace"]).await?;
    if stored::replaces(&meta, workspace) {
        // A newer version makes the connected tabs close: they would write the old format.
        let newer = db.version() + 1.;
        db.close();
        db = idb::open_version(name, newer).await?;
        // With nothing to keep, start over: a build older than this one cannot open a raised
        // version. No tab is connected, so none can add a change between the check and this.
        if !stored::unsent(&idb::read_all(&db).await?) {
            db.close();
            idb::delete(name).await?;
            db = idb::open(name).await?;
        }
    }
    let entries = idb::update(&db, move |store, entries| {
        let changes = stored::prepare(&entries, workspace);
        changes.iter().try_for_each(|c| request(store, c))?;
        Ok(stored::applied(entries, changes))
    })
    .await?;
    Ok((db, entries))
}

impl WebStore {
    /// Open (creating if needed) the database `name` of `workspace`. One written by another
    /// schema loses its synced rows, never its unsent changes, and the app bootstraps again.
    pub async fn open(name: &str, workspace: Uuid) -> Result<WebStore, LocalStoreError> {
        // One tab at a time: two replacing the data at once would cut each other off.
        let (granted, turn) = oneshot::channel();
        let opening = lock::hold(&format!("tracklet-open:{name}"), move || {
            let _ = granted.send(());
        });
        let _ = turn.await;
        let prepared = prepared(name, workspace).await;
        opening.release();
        let (db, entries) = prepared.map_err(fail)?;
        let mirror = Mirror(
            entries
                .iter()
                .filter(|(k, _)| Mirror::is_synced(k))
                .cloned()
                .collect(),
        );
        let mut mem = Mem::default();
        stored::parse(entries, &mut mem).map_err(fail)?;
        let (tx, rx) = mpsc::unbounded();
        let leader = tx.clone();
        let lock = lock::hold(&format!("tracklet-db:{name}"), move || {
            let _ = leader.unbounded_send(Write::Lead);
        });
        wasm_bindgen_futures::spawn_local(writer(db, mirror, rx, lock));
        Ok(WebStore {
            handle: WebHandle {
                tx,
                mem: Arc::new(Mutex::new(mem)),
            },
        })
    }

    pub fn handle(&self) -> WebHandle {
        self.handle.clone()
    }

    /// Close once the writes queued so far are committed.
    pub fn close(self) {
        let _ = self.handle.tx.unbounded_send(Write::Close);
    }
}

impl WebHandle {
    fn send(&self, write: Write) -> Result<(), LocalStoreError> {
        self.tx.unbounded_send(write).map_err(fail)
    }

    pub fn save_ui_snapshot(&self, bytes: Vec<u8>) {
        self.mem.lock().ui = Some(bytes.clone());
        let _ = self.send(Write::Ui(bytes));
    }
}

impl LocalStore for WebHandle {
    fn load(&mut self) -> Result<Option<LoadedState>, LocalStoreError> {
        Ok(self.mem.lock().loaded.take())
    }

    fn apply(&mut self, batch: PersistBatch) -> Result<(), LocalStoreError> {
        {
            let mut mem = self.mem.lock();
            if batch.replace_all {
                mem.search.clear();
            }
            for ((_, id), row) in &batch.rows {
                match row {
                    Some(r) => index(&mut mem.search, r),
                    None => mem.search.remove(id),
                }
            }
        }
        self.send(Write::Batch(Box::new(batch)))
    }

    fn mark_loaded(&mut self, keys: Vec<(ModelKind, String, Uuid)>) -> Result<(), LocalStoreError> {
        self.send(Write::Loaded(keys))
    }

    fn save_ui_snapshot(&mut self, bytes: Vec<u8>) -> Result<(), LocalStoreError> {
        WebHandle::save_ui_snapshot(self, bytes);
        Ok(())
    }

    fn load_ui_snapshot(&mut self) -> Result<Option<Vec<u8>>, LocalStoreError> {
        Ok(self.mem.lock().ui.clone())
    }

    fn search(&mut self, query: &str, limit: usize) -> Result<Vec<Uuid>, LocalStoreError> {
        Ok(self.mem.lock().search.search(query, limit))
    }

    fn search_comments(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<CommentHit>, LocalStoreError> {
        let hits = self.mem.lock().search.search_comments(query, limit);
        Ok(hits
            .into_iter()
            .map(|(issue, comment, snippet)| CommentHit {
                issue,
                comment,
                snippet,
            })
            .collect())
    }
}

impl LocalStore for WebStore {
    fn load(&mut self) -> Result<Option<LoadedState>, LocalStoreError> {
        self.handle.load()
    }
    fn apply(&mut self, batch: PersistBatch) -> Result<(), LocalStoreError> {
        self.handle.apply(batch)
    }
    fn mark_loaded(&mut self, keys: Vec<(ModelKind, String, Uuid)>) -> Result<(), LocalStoreError> {
        self.handle.mark_loaded(keys)
    }
    fn save_ui_snapshot(&mut self, bytes: Vec<u8>) -> Result<(), LocalStoreError> {
        LocalStore::save_ui_snapshot(&mut self.handle, bytes)
    }
    fn load_ui_snapshot(&mut self) -> Result<Option<Vec<u8>>, LocalStoreError> {
        self.handle.load_ui_snapshot()
    }
    fn search(&mut self, query: &str, limit: usize) -> Result<Vec<Uuid>, LocalStoreError> {
        self.handle.search(query, limit)
    }
    fn search_comments(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<CommentHit>, LocalStoreError> {
        self.handle.search_comments(query, limit)
    }
}

pub async fn delete_database(name: &str) -> Result<(), LocalStoreError> {
    idb::delete(name).await.map_err(fail)
}

/// Whether `name` holds changes the server has not acknowledged. A database that cannot be read
/// counts as holding some: never destroy what is unknown.
pub async fn has_unsent(name: &str) -> bool {
    let Ok(db) = idb::open(name).await else {
        return true;
    };
    let entries = idb::read_all(&db).await;
    db.close();
    entries.map_or(true, |e| stored::unsent(&e))
}
