//! Local undo / redo history of [`ClientCore`]: field mutations (stored inverse ops) and
//! collaborative text edits (Loro), interleaved in one stack.
//! Owns: the history entries, the per-field text replicas, `edit_text`, `undo`, `redo`.
//! Invariant: undoing never removes someone else's change. Text steps undo only the local
//! operations (Loro `UndoManager`, on a replica that first imports the current value); a comment
//! that changed elsewhere since it was created or restored is not deleted by undo.
//! Not allowed: IO, clocks.
use super::*;
use model::richtext::{self, RichDoc};

const CHANGED_ELSEWHERE: &str = "Comment changed elsewhere, kept as it is";

/// A rich-text field of one row.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TextKey {
    model: ModelKind,
    id: Uuid,
    field: String,
}

enum Step {
    /// Inverse operations, plus the comment bodies they expect to find before deleting them.
    Ops {
        ops: Vec<Op>,
        guards: Vec<(Uuid, String)>,
    },
    /// One step of the text replica's own undo (or redo) stack.
    Text(TextKey),
}

pub(super) struct UndoEntry {
    tx_id: Uuid,
    step: Step,
}

/// Both stacks and the text replicas their `Text` steps refer to.
#[derive(Default)]
pub(super) struct History {
    undo: Vec<UndoEntry>,
    redo: Vec<UndoEntry>,
    texts: HashMap<TextKey, RichDoc>,
}

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Undo,
    Redo,
}

impl History {
    /// Fold the fields of a coalesced edit into the inverse recorded for transaction `tx_id`.
    pub(super) fn coalesce(&mut self, tx_id: Uuid, before: &Row, fields: &Fields) {
        let Some(entry) = self.undo.iter_mut().find(|u| u.tx_id == tx_id) else {
            return;
        };
        if let Step::Ops { ops, .. } = &mut entry.step
            && let Some(Op::Update { fields: inv, .. }) = ops.first_mut()
        {
            for k in fields.keys() {
                inv.entry(k.clone())
                    .or_insert_with(|| before.fields.get(k).cloned().unwrap_or(Value::Null));
            }
        }
    }

    /// The server refused `tx`: its history steps must never run (they would overwrite others).
    pub(super) fn forget(&mut self, tx: &Transaction) {
        let text_keys: Vec<TextKey> = tx
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::LoroUpdate {
                    model, id, field, ..
                } => Some(TextKey {
                    model: *model,
                    id: *id,
                    field: field.clone(),
                }),
                _ => None,
            })
            .filter(|k| self.texts.contains_key(k))
            .collect();
        // A replica holding refused operations cannot produce acceptable updates any more.
        for k in &text_keys {
            self.texts.remove(k);
        }
        for stack in [&mut self.undo, &mut self.redo] {
            stack.retain(|e| {
                e.tx_id != tx.tx_id && !matches!(&e.step, Step::Text(k) if text_keys.contains(k))
            });
        }
    }
}

fn body_text(row: &Row, field: &str) -> String {
    match row.fields.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b),
        _ => String::new(),
    }
}

impl ClientCore {
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }
    /// Transaction the next `undo` would revert (lets a toast offer "Undo" only while it still
    /// refers to its own action).
    pub fn undo_head(&self) -> Option<Uuid> {
        self.history.undo.last().map(|e| e.tx_id)
    }

    /// Comments that `ops` would delete, with the text they hold now.
    fn comment_guards(&self, ops: &[Op]) -> Vec<(Uuid, String)> {
        ops.iter()
            .filter_map(|op| match op {
                Op::Delete {
                    model: ModelKind::Comment,
                    id,
                } => self
                    .pool
                    .get(ModelKind::Comment, *id)
                    .map(|r| (*id, body_text(r, "body"))),
                _ => None,
            })
            .collect()
    }

    /// Whether a reaction op of a history step would change nothing any more: already added or
    /// removed from another device, or its issue / comment is gone (the server would refuse it).
    /// `step` lists the step's ops, which may bring the target back first.
    fn is_moot_reaction(&self, op: &Op, step: &[Op]) -> bool {
        let (ModelKind::Reaction, id) = op.target() else {
            return false;
        };
        let present = self.pool.get(ModelKind::Reaction, id).is_some();
        let Op::Insert { fields, .. } = op else {
            return matches!(op, Op::Delete { .. }) && !present;
        };
        let gone = |model, field: &str| {
            fields.get(field).and_then(Value::as_id).is_some_and(|id| {
                self.pool.get(model, id).is_none()
                    && !step
                        .iter()
                        .any(|o| matches!(o, Op::Insert { .. }) && o.target() == (model, id))
            })
        };
        present || gone(ModelKind::Issue, "issue_id") || gone(ModelKind::Comment, "comment_id")
    }

    fn ops_entry(&self, tx_id: Uuid, ops: Vec<Op>) -> UndoEntry {
        let guards = self.comment_guards(&ops);
        UndoEntry {
            tx_id,
            step: Step::Ops { ops, guards },
        }
    }

    /// Record a new user action: `inverse` undoes it. Actions with nothing to revert (raw text
    /// updates, which have their own editor undo) leave the history alone.
    pub(super) fn record_action(&mut self, tx_id: Uuid, inverse: Vec<Op>) {
        if inverse.is_empty() {
            return;
        }
        let entry = self.ops_entry(tx_id, inverse);
        self.history.undo.push(entry);
        self.history.redo.clear();
    }

    /// Apply a change the user did not ask for (mark as read when a row is shown): synced like
    /// any other, but `undo` skips it and redo steps survive it.
    pub fn mutate_untracked(&mut self, ops: Vec<Op>, now_ms: i64) -> Result<Uuid, ValidationError> {
        let tx_id = self.new_id();
        self.apply_local(tx_id, ops, now_ms)?;
        Ok(tx_id)
    }

    /// Edit a rich-text field as one undoable step. `plan` gets the current plain text and
    /// returns the splice to apply, `(char position, chars removed, inserted text)`. Returns the
    /// transaction id, or `None` when the row is gone or `plan` changes nothing.
    pub fn edit_text(
        &mut self,
        model: ModelKind,
        id: Uuid,
        field: &str,
        plan: impl FnOnce(&str) -> Option<(usize, usize, String)>,
        now_ms: i64,
    ) -> Result<Option<Uuid>, ValidationError> {
        let key = TextKey {
            model,
            id,
            field: field.to_string(),
        };
        let Some(current) = self.text_value(&key) else {
            return Ok(None);
        };
        let Some((pos, len, ins)) = plan(&richtext::to_plain(&current)) else {
            return Ok(None);
        };
        if len == 0 && ins.is_empty() {
            return Ok(None);
        }
        let doc = self
            .history
            .texts
            .entry(key.clone())
            .or_insert_with(|| RichDoc::from_snapshot(&current));
        doc.import(&current);
        // Close any typing group on both sides so this edit is exactly one step.
        doc.checkpoint();
        let update = doc.edit(pos, len, &ins, None);
        doc.checkpoint();
        let tx_id = self.new_id();
        self.apply_local(tx_id, vec![Self::text_op(&key, update)], now_ms)?;
        self.history.undo.push(UndoEntry {
            tx_id,
            step: Step::Text(key),
        });
        self.history.redo.clear();
        Ok(Some(tx_id))
    }

    /// Current bytes of a text field; `None` when the row no longer exists.
    fn text_value(&self, key: &TextKey) -> Option<Vec<u8>> {
        let row = self.pool.get(key.model, key.id)?;
        Some(match row.fields.get(&key.field) {
            Some(Value::Bytes(b)) => b.clone(),
            _ => vec![],
        })
    }

    fn text_op(key: &TextKey, update: Vec<u8>) -> Op {
        Op::LoroUpdate {
            model: key.model,
            id: key.id,
            field: key.field.clone(),
            update,
        }
    }

    pub fn undo(&mut self, now_ms: i64) -> Option<Uuid> {
        self.step(Dir::Undo, now_ms)
    }

    pub fn redo(&mut self, now_ms: i64) -> Option<Uuid> {
        self.step(Dir::Redo, now_ms)
    }

    /// Apply the newest step of one stack and push its opposite on the other. Steps that no
    /// longer apply (row gone, text already removed by someone else) are dropped and the next
    /// one runs, so one key press always does something visible or says why not.
    fn step(&mut self, dir: Dir, now_ms: i64) -> Option<Uuid> {
        loop {
            let stack = match dir {
                Dir::Undo => &mut self.history.undo,
                Dir::Redo => &mut self.history.redo,
            };
            let entry = stack.pop()?;
            let done = match entry.step {
                Step::Ops { ops, guards } => {
                    let changed = guards.iter().any(|(id, text)| {
                        self.pool
                            .get(ModelKind::Comment, *id)
                            .is_some_and(|r| body_text(r, "body") != *text)
                    });
                    if changed {
                        self.events.push(Event::Toast(CHANGED_ELSEWHERE.into()));
                        return None;
                    }
                    let live: Vec<Op> = ops
                        .iter()
                        .filter(|op| !self.is_moot_reaction(op, &ops))
                        .cloned()
                        .collect();
                    if live.is_empty() {
                        continue;
                    }
                    let tx_id = self.new_id();
                    let inverse = self.apply_local(tx_id, live, now_ms).ok()?;
                    self.ops_entry(tx_id, inverse)
                }
                Step::Text(key) => {
                    let Some(update) = self.step_text(&key, dir) else {
                        continue;
                    };
                    let tx_id = self.new_id();
                    let op = Self::text_op(&key, update);
                    self.apply_local(tx_id, vec![op], now_ms).ok()?;
                    UndoEntry {
                        tx_id,
                        step: Step::Text(key),
                    }
                }
            };
            let tx_id = done.tx_id;
            match dir {
                Dir::Undo => self.history.redo.push(done),
                Dir::Redo => self.history.undo.push(done),
            }
            return Some(tx_id);
        }
    }

    /// Run the replica's undo / redo on top of the current value; the update to send, if the
    /// visible text or formatting changed.
    fn step_text(&mut self, key: &TextKey, dir: Dir) -> Option<Vec<u8>> {
        let current = self.text_value(key)?;
        let doc = self.history.texts.get_mut(key)?;
        doc.import(&current);
        let before = doc.layout();
        let update = match dir {
            Dir::Undo => doc.undo()?,
            Dir::Redo => doc.redo()?,
        };
        (doc.layout() != before).then_some(update)
    }
}
