//! Looking rows up by what they point at or are numbered, without reading a whole table.
//!
//! An index is made the first time something is looked up through it and is then kept with the
//! snapshot: a newer version shares it until a change moves a row from one value to another.
//! Owns: `Key`, `Indexes`. Not allowed: permissions (see `workspace`).
use model::{ModelKind, Row, Value};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use uuid::Uuid;

/// A value rows are looked up by: what a field points at, or its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Id(Uuid),
    Int(i64),
}

impl Key {
    /// The value `row` has in `field`, if it is one that can be looked up.
    pub fn of(row: &Row, field: &str) -> Option<Key> {
        row.id_field(field).map(Key::Id).or_else(|| {
            let number = row.get(field).and_then(Value::as_int);
            number.map(Key::Int)
        })
    }
}

/// The ids of the rows holding each value.
type Index = HashMap<Key, Arc<Vec<Uuid>>>;

/// What an index is of: a kind of row and one of its fields.
type Of = (ModelKind, &'static str);

/// The indexes of one version of a workspace, each made once.
#[derive(Default)]
pub struct Indexes(RwLock<HashMap<Of, Arc<OnceLock<Index>>>>);

/// A newer version starts from the indexes already made. One still being made belongs to the
/// version it is being made from: its rows may differ from the newer one's.
impl Clone for Indexes {
    fn clone(&self) -> Indexes {
        let made = self.0.read();
        let made = made.iter().filter(|(_, index)| index.get().is_some());
        Indexes(RwLock::new(
            made.map(|(of, index)| (*of, index.clone())).collect(),
        ))
    }
}

impl Indexes {
    /// The ids of the rows of `model` whose `field` holds `key`; `rows` are all of the kind's,
    /// read only when this index is not made yet.
    pub fn find<'a>(
        &self,
        model: ModelKind,
        field: &'static str,
        key: Key,
        rows: impl Iterator<Item = &'a Row>,
    ) -> Arc<Vec<Uuid>> {
        let known = self.0.read().get(&(model, field)).cloned();
        let index = known.unwrap_or_else(|| {
            let mut indexes = self.0.write();
            indexes.entry((model, field)).or_default().clone()
        });
        let index = index.get_or_init(|| {
            let mut found: HashMap<Key, Vec<Uuid>> = HashMap::new();
            for row in rows {
                if let Some(key) = Key::of(row, field) {
                    found.entry(key).or_default().push(row.id);
                }
            }
            found
                .into_iter()
                .map(|(key, ids)| (key, Arc::new(ids)))
                .collect()
        });
        index.get(&key).cloned().unwrap_or_default()
    }

    /// The row `id` of `model` is now `new` where it was `old`.
    pub fn moved(&mut self, model: ModelKind, id: Uuid, old: Option<&Row>, new: Option<&Row>) {
        for ((of, field), index) in self.0.get_mut() {
            if *of != model {
                continue;
            }
            let was = old.and_then(|r| Key::of(r, field));
            let is = new.and_then(|r| Key::of(r, field));
            if was == is {
                continue;
            }
            // Copied if an older version still reads it.
            let Some(index) = Arc::make_mut(index).get_mut() else {
                continue;
            };
            if let Some(was) = was
                && let Some(ids) = index.get_mut(&was)
            {
                Arc::make_mut(ids).retain(|other| *other != id);
                if ids.is_empty() {
                    index.remove(&was);
                }
            }
            if let Some(is) = is {
                Arc::make_mut(index.entry(is).or_default()).push(id);
            }
        }
    }
}
