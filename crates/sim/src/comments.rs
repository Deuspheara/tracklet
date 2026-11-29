//! Comment churn: authors extend, delete and restore their comments, also from a second device
//! that has not heard of the delete. Invariant: a text edit the server accepted is in the
//! comment whenever that comment exists at the end (delete wins meanwhile, undo loses nothing).
//! Owns: `Sim::comment_action`, `Sim::verify_comment_edits`.
use super::*;

#[derive(Default)]
pub(super) struct CommentLog {
    /// Accepted or not, each text edit sent: transaction, comment, the unique marker it added.
    edits: Vec<(Uuid, Uuid, String)>,
    /// Comments a client deleted, with the body the server held: what its other device shows.
    stale: Vec<(usize, Uuid, Vec<u8>)>,
}

fn body_of(row: &Row) -> Vec<u8> {
    match row.get("body") {
        Some(Value::Bytes(b)) => b.clone(),
        _ => vec![],
    }
}

/// An update appending `marker` to `body`.
fn append(body: &[u8], marker: &str) -> Vec<u8> {
    let end = richtext::to_plain(body).chars().count();
    richtext::edit(body, end, 0, marker).0
}

fn text_op(id: Uuid, update: Vec<u8>) -> Op {
    Op::LoroUpdate {
        model: ModelKind::Comment,
        id,
        field: "body".into(),
        update,
    }
}

impl Sim {
    /// One step of a comment's author: edit it, delete it, undo, or edit it on the other device.
    pub(super) fn comment_action(&mut self, ci: usize, now: i64) -> Result<Uuid, ValidationError> {
        let user = self.clients[ci].user;
        let mut own: Vec<(Uuid, Vec<u8>)> = self.clients[ci]
            .core
            .pool
            .all(ModelKind::Comment)
            .filter(|r| r.id_field("author_id") == Some(user))
            .map(|r| (r.id, body_of(r)))
            .collect();
        own.sort();
        let marker = format!("[{}]", self.comments.edits.len());
        let roll = self.rng.random_range(0..10);
        let deleted: Vec<(Uuid, Vec<u8>)> = self
            .comments
            .stale
            .iter()
            .filter(|s| s.0 == ci)
            .map(|s| (s.1, s.2.clone()))
            .collect();
        if roll < 3
            && let Some((id, body)) = self.pick(&deleted)
        {
            // The other device, still showing the comment, writes into it.
            let t = tx(vec![text_op(id, append(&body, &marker))]);
            self.comments.edits.push((t.tx_id, id, marker));
            let _ = block_on(self.engine.mutate(&self.ctx(ci), t));
            self.route_bus();
            return Ok(Uuid::nil());
        }
        let Some((id, body)) = self.pick(&own) else {
            return Ok(Uuid::nil());
        };
        if roll < 6 {
            // A second device shows what the server holds, not this device's unsent edits.
            let ws = self.world.ws;
            if let Ok(Some(row)) = block_on(self.engine.store.get(ws, ModelKind::Comment, id)) {
                self.comments.stale.push((ci, id, body_of(&row)));
            }
            let delete = Op::Delete {
                model: ModelKind::Comment,
                id,
            };
            let sent = self.clients[ci].core.mutate(vec![delete], now)?;
            if self.rng.random_bool(0.5) {
                self.clients[ci].core.undo(now);
            }
            return Ok(sent);
        }
        let sent = self.clients[ci]
            .core
            .mutate(vec![text_op(id, append(&body, &marker))], now)?;
        self.comments.edits.push((sent, id, marker));
        Ok(sent)
    }

    pub(super) fn verify_comment_edits(&self, rows: &[Row]) -> Result<(), String> {
        let mut st = block_on(self.store.begin(self.world.ws)).map_err(|e| e.to_string())?;
        for (tx_id, comment, marker) in &self.comments.edits {
            let Some(row) = rows
                .iter()
                .find(|r| r.model == ModelKind::Comment && r.id == *comment)
            else {
                continue;
            };
            let accepted = block_on(st.tx_result(*tx_id))
                .map_err(|e| e.to_string())?
                .is_some_and(|r| r.ok);
            let text = richtext::to_plain(&body_of(row));
            if accepted && !text.contains(marker.as_str()) {
                return Err(format!(
                    "comment {comment} lost the accepted edit {marker}: `{text}`"
                ));
            }
        }
        Ok(())
    }
}
