//! What the database's keys and values mean when it is opened: what a change of format or of
//! workspace may forget, and what is read back. No IndexedDB here, so it is tested natively.
//!
//! Keys: `m:*` metadata, `r:<model>:<id>` rows, `o:<tx id>` outbox, `h:<workspace>:<tx id>` unsent
//! changes held aside (empty workspace: unreadable, never put back), `l:<model>:<field>:<value>`
//! lazy loads done, `u:main` UI snapshot.
//! Invariant: an unsent change is moved, never deleted, and its bytes are never rewritten.
use crate::search::SearchIndex;
use model::*;
use protocol::Transaction;
use std::collections::BTreeMap;
use sync_client::LoadedState;
use uuid::Uuid;

/// The entries of the database: `(key, value)` in key order.
pub type Entries = [(String, Vec<u8>)];

/// One change to the key-value store.
pub enum Change {
    Put(String, Vec<u8>),
    Delete(String),
    /// Every key starting with `<prefix>:`.
    Clear(char),
}

impl Change {
    /// Unsent changes belong to the tab that made them: any tab writes its own.
    #[cfg(target_family = "wasm")]
    pub fn is_outbox(&self) -> bool {
        matches!(self, Change::Put(k, _) | Change::Delete(k) if k.starts_with("o:"))
    }
}

#[derive(Default)]
pub struct Mem {
    /// What the database held when it opened; taken by the first `load`.
    pub loaded: Option<LoadedState>,
    pub search: SearchIndex,
    pub ui: Option<Vec<u8>>,
}

fn value<'a>(entries: &'a Entries, key: &str) -> Option<&'a [u8]> {
    entries
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_slice())
}

/// Whether the database holds changes the server has not acknowledged, held ones included.
pub fn unsent(entries: &Entries) -> bool {
    entries
        .iter()
        .any(|(k, _)| k.starts_with("o:") || k.starts_with("h:"))
}

/// What the database holds once `changes` are written over `entries`.
pub fn applied(entries: Vec<(String, Vec<u8>)>, changes: Vec<Change>) -> Vec<(String, Vec<u8>)> {
    let mut db: BTreeMap<String, Vec<u8>> = entries.into_iter().collect();
    for change in changes {
        match change {
            Change::Put(k, v) => {
                db.insert(k, v);
            }
            Change::Delete(k) => {
                db.remove(&k);
            }
            Change::Clear(prefix) => db.retain(|k, _| !k.starts_with(&format!("{prefix}:"))),
        }
    }
    db.into_iter().collect()
}

/// Whether another schema wrote the database.
fn other_schema(entries: &Entries) -> bool {
    value(entries, "m:schema") != Some(&SCHEMA_HASH.to_le_bytes())
}

/// The workspace whose data the database holds, when it is not `workspace`.
fn other_workspace(entries: &Entries, workspace: Uuid) -> Option<Uuid> {
    let stored = Uuid::from_slice(value(entries, "m:workspace")?).ok()?;
    (stored != workspace).then_some(stored)
}

/// Whether opening will forget synced data that tabs still connected would go on writing.
pub fn replaces(entries: &Entries, workspace: Uuid) -> bool {
    !entries.is_empty() && (other_schema(entries) || other_workspace(entries, workspace).is_some())
}

/// What makes the database fit this build and `workspace` without losing a change never sent, to
/// be written in one transaction:
/// - another schema keeps the unsent changes and forgets the synced rows;
/// - another workspace's changes are held aside until that workspace opens the database again;
/// - a change this build cannot read, and every later one, is held aside for good.
pub fn prepare(entries: &Entries, workspace: Uuid) -> Vec<Change> {
    let mut out = vec![];
    let other = other_workspace(entries, workspace);
    let under = |prefix: String| {
        entries
            .iter()
            .filter_map(move |(k, v)| Some((k.strip_prefix(&prefix)?.to_string(), v)))
    };
    let mut outbox: BTreeMap<String, &Vec<u8>> = under("o:".into()).collect();
    if let Some(theirs) = other {
        for (id, v) in std::mem::take(&mut outbox) {
            out.push(Change::Put(format!("h:{theirs}:{id}"), v.clone()));
            out.push(Change::Delete(format!("o:{id}")));
        }
    }
    if other.is_some() || other_schema(entries) {
        out.extend([Change::Clear('r'), Change::Clear('l')]);
        for key in ["m:cursor", "m:groups", "u:main"] {
            if value(entries, key).is_some() {
                out.push(Change::Delete(key.into()));
            }
        }
    }
    // Written only when they differ: an ordinary reopen writes nothing, so a full disk does not
    // stop it.
    for (key, want) in [
        ("m:schema", SCHEMA_HASH.to_le_bytes().to_vec()),
        ("m:workspace", workspace.as_bytes().to_vec()),
    ] {
        if value(entries, key) != Some(&want) {
            out.push(Change::Put(key.into(), want));
        }
    }
    for (id, v) in under(format!("h:{workspace}:")) {
        out.push(Change::Put(format!("o:{id}"), v.clone()));
        out.push(Change::Delete(format!("h:{workspace}:{id}")));
        outbox.insert(id, v);
    }
    // A later change may build on one this build cannot read (rename what it created), and the
    // server drops an update to a missing row as if it had won: hold it and all that follow.
    // Held under no workspace: put back by itself, it would replay after newer changes.
    let unreadable = outbox
        .into_iter()
        .skip_while(|(_, v)| rmp_serde::from_slice::<Transaction>(v).is_ok());
    for (id, v) in unreadable {
        out.push(Change::Put(format!("h::{id}"), v.clone()));
        out.push(Change::Delete(format!("o:{id}")));
    }
    out
}

/// Say it in the browser's console.
pub fn report(message: &str) {
    #[cfg(target_family = "wasm")]
    web_sys::console::error_1(&format!("local store: {message}").into());
    #[cfg(not(target_family = "wasm"))]
    let _ = message;
}

/// Put an issue or a comment in the search index; other rows are not searched.
pub fn index(search: &mut SearchIndex, row: &Row) {
    let plain = |field: &str| match row.get(field) {
        Some(Value::Bytes(b)) if !b.is_empty() => richtext::to_plain(b),
        _ => String::new(),
    };
    match row.model {
        ModelKind::Issue => search.put(row.id, row.str("title"), &plain("description")),
        ModelKind::Comment => {
            let issue = row.id_field("issue_id").unwrap_or_default();
            search.put_comment(row.id, issue, &plain("body"));
        }
        _ => {}
    }
}

/// One stored row; `None` for a model this build does not have.
fn row(rest: &str, value: &[u8]) -> Result<Option<Row>, String> {
    let key = rest
        .split_once(':')
        .and_then(|(m, id)| Some((ModelKind::from_name(m)?, id.parse::<Uuid>().ok()?)));
    let Some((model, id)) = key else {
        return Ok(None);
    };
    let (fields, groups) = rmp_serde::from_slice(value).map_err(|e| e.to_string())?;
    Ok(Some(Row {
        model,
        id,
        fields,
        groups,
    }))
}

/// Read a prepared database into `mem`.
pub fn parse(entries: Vec<(String, Vec<u8>)>, mem: &mut Mem) -> Result<(), String> {
    let mut state = LoadedState::default();
    let mut cursor = None;
    let mut unreadable = None;
    for (key, value) in entries {
        let mut parts = key.splitn(2, ':');
        match (parts.next(), parts.next()) {
            (Some("m"), Some("cursor")) => {
                cursor = value.try_into().ok().map(i64::from_le_bytes);
            }
            (Some("m"), Some("groups")) => match rmp_serde::from_slice(&value) {
                Ok(groups) => state.groups = groups,
                Err(e) => unreadable = Some(e.to_string()),
            },
            (Some("m"), Some("workspace")) => {
                state.workspace_id = Uuid::from_slice(&value).ok();
            }
            (Some("r"), Some(rest)) => match row(rest, &value) {
                Ok(row) => state.rows.extend(row),
                Err(e) => unreadable = Some(e),
            },
            (Some("o"), _) => {
                let tx: Transaction = rmp_serde::from_slice(&value).map_err(|e| e.to_string())?;
                state.outbox.push(tx);
            }
            (Some("h"), _) => state.held += 1,
            (Some("l"), Some(rest)) => {
                let mut p = rest.splitn(3, ':');
                if let (Some(m), Some(f), Some(v)) = (p.next(), p.next(), p.next())
                    && let (Some(m), Ok(v)) = (ModelKind::from_name(m), v.parse())
                {
                    state.loaded_keys.push((m, f.to_string(), v));
                }
            }
            (Some("u"), _) => mem.ui = Some(value),
            _ => {}
        }
    }
    // Synced data this build cannot read must not hide the unsent changes: it is left out, and
    // the missing cursor asks for a bootstrap, which replaces it.
    if let Some(e) = unreadable {
        report(&format!("stored data unreadable, fetching it again: {e}"));
        cursor = None;
        state.rows.clear();
        state.groups.clear();
        state.loaded_keys.clear();
    }
    for row in &state.rows {
        index(&mut mem.search, row);
    }
    // Without a cursor nothing was ever synced; 0 then asks for a bootstrap, and the unsent
    // changes are replayed over it.
    if cursor.is_some() || !state.outbox.is_empty() || state.held > 0 {
        state.cursor = cursor.unwrap_or_default();
        mem.loaded = Some(state);
    }
    Ok(())
}

#[cfg(test)]
#[path = "stored_tests.rs"]
mod tests;
