//! Reminders (`Reminder`): when one is due the server removes it, and in the same transaction
//! notifies its user about the issue. A reminder its user removes says nothing.
//! Owns: `Engine::run_reminders`, `Work::note_reminder`. Entry points: the server's minute job,
//! the delete pipeline.
use super::{Engine, EngineError, Reject, Work};
use crate::testkit::{system_ctx, tx};
use model::*;
use protocol::{Op, ServerMsg};
use uuid::Uuid;

impl Work<'_> {
    /// Called for every removed row: a due reminder removed by the server is delivered.
    pub(super) async fn note_reminder(&mut self, row: &Row) -> Result<(), Reject> {
        if row.model != ModelKind::Reminder || !self.p.system || row.int("due_at") > self.ts {
            return Ok(());
        }
        let (Some(user), Some(issue)) = (row.id_field("user_id"), row.id_field("issue_id")) else {
            return Ok(());
        };
        // Not about an issue that is gone or waiting to be purged.
        let there = self.tx.get(ModelKind::Issue, issue).await?.is_some()
            && self
                .tx
                .get(ModelKind::IssueTrash, issue_trash_id(issue))
                .await?
                .is_none();
        if !there || user != self.p.user_id {
            return Ok(());
        }
        let key = format!("reminder_notification:{}:{}", row.id, row.int("due_at"));
        let id = Uuid::new_v5(&NS, key.as_bytes());
        self.insert_notification(id, user, NOTIFICATION_REMINDER, Some(issue))
            .await
    }
}

impl Engine {
    /// Deliver the reminders of `ws` that are due; returns how many were.
    pub async fn run_reminders(&self, ws: Uuid) -> Result<usize, EngineError> {
        let mut read = self.store.begin(ws).await?;
        let pending = read.find(ModelKind::Reminder, "queue_id", ws).await?;
        drop(read);
        let now = self.clock.now_ms();
        let mut done = 0;
        for r in pending.iter().filter(|r| r.int("due_at") <= now) {
            let Some(user) = r.id_field("user_id") else {
                continue;
            };
            let remove = Op::Delete {
                model: ModelKind::Reminder,
                id: r.id,
            };
            // In the user's name: the notification says it is theirs.
            match self.mutate(&system_ctx(ws, user), tx(vec![remove])).await? {
                ServerMsg::Ack { .. } => done += 1,
                other => tracing::warn!(%ws, reminder = %r.id, ?other, "reminder refused"),
            }
        }
        Ok(done)
    }
}
