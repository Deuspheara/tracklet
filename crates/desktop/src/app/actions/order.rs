//! Placing issues: move them to a column or group and give them fractional sort keys at an exact
//! position, in one undoable transaction.
//!
//! Owns: `Placement`, `impl Tracklet` `place_issues`.
//! Entry points: `place_issues` (board drag and keyboard moves, list row drag).
//! Depends on: `model::fracindex` (the keys of an insert), `Tracklet::mutate`.
use crate::app::Tracklet;
use gpui::Context;
use model::fracindex::for_insert as keys_for_insert;
use model::*;
use protocol::Op;
use uuid::Uuid;

/// One issue being placed: the property that changes with the move, if any.
pub struct Placement {
    pub issue: Uuid,
    pub change: Option<(&'static str, Value)>,
}

impl Tracklet {
    /// Apply `moves`; with `order` = (the destination's issues without the moved ones, insertion
    /// index) they also get sort keys placing them there in order. `toast`: offer Undo with this
    /// text. Nothing is written when nothing changes.
    pub fn place_issues(
        &mut self,
        moves: Vec<Placement>,
        order: Option<(Vec<Uuid>, usize)>,
        toast: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let key_of = |this: &Self, id: Uuid| {
            this.sync.read(|c| {
                c.pool
                    .get(ModelKind::Issue, id)
                    .map(|r| r.str("sort_key").to_string())
                    .unwrap_or_default()
            })
        };
        let mut updates: Vec<(Uuid, Fields)> = moves
            .iter()
            .map(|m| {
                let mut f = Fields::new();
                if let Some((field, value)) = &m.change {
                    f.insert((*field).to_string(), value.clone());
                }
                (m.issue, f)
            })
            .collect();
        if let Some((others, index)) = order {
            let keys: Vec<String> = others.iter().map(|id| key_of(self, *id)).collect();
            let (fresh, shifted) = keys_for_insert(&keys, index, updates.len());
            for ((_, f), k) in updates.iter_mut().zip(fresh) {
                f.insert("sort_key".into(), Value::Str(k));
            }
            for (i, k) in shifted {
                let mut f = Fields::new();
                f.insert("sort_key".into(), Value::Str(k));
                updates.push((others[i], f));
            }
        }
        let ops: Vec<Op> = updates
            .into_iter()
            .filter(|(_, f)| !f.is_empty())
            .map(|(id, fields)| Op::Update {
                model: ModelKind::Issue,
                id,
                fields,
            })
            .collect();
        if ops.is_empty() {
            return;
        }
        match toast {
            Some(text) => self.mutate_with_undo_toast(ops, text, cx),
            None => self.mutate(ops, cx),
        }
    }
}
