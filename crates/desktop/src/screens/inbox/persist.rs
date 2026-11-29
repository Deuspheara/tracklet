//! Persisted triage state of notifications (snooze / archive) as `NotificationState` rows.
//! Owns: `persist_notification_state`, `mark_all_notifications_read`.
//! One row per notification (id derived from the notification id), private to its user, so the
//! state follows the user across devices. The local sets in `InboxUi` stay as the instant overlay.
use super::*;
use model::Entity as _;
use model::{NotificationState, notification_state_id};

impl Tracklet {
    /// Write the snooze / archive columns of several notifications in one transaction.
    /// `None` leaves a column alone, `Some(None)` clears it.
    pub(crate) fn persist_notification_state(
        &mut self,
        ids: &[Uuid],
        snoozed: Option<Option<i64>>,
        archived: Option<Option<i64>>,
        cx: &mut Context<Self>,
    ) {
        let me = self.me;
        let ops: Vec<Op> = ids
            .iter()
            .map(|nid| {
                let sid = notification_state_id(*nid);
                let exists = self
                    .sync
                    .read(|c| c.pool.get(ModelKind::NotificationState, sid).is_some());
                let opt = |v: Option<i64>| v.map_or(Value::Null, Value::Int);
                if exists {
                    let mut f = Fields::new();
                    if let Some(s) = snoozed {
                        f.insert("snoozed_until".into(), opt(s));
                    }
                    if let Some(a) = archived {
                        f.insert("archived_at".into(), opt(a));
                    }
                    Op::Update {
                        model: ModelKind::NotificationState,
                        id: sid,
                        fields: f,
                    }
                } else {
                    Op::Insert {
                        model: ModelKind::NotificationState,
                        id: sid,
                        fields: NotificationState {
                            id: sid,
                            user_id: me,
                            notification_id: *nid,
                            snoozed_until: snoozed.flatten(),
                            archived_at: archived.flatten(),
                        }
                        .to_fields(),
                    }
                }
            })
            .collect();
        for chunk in ops.chunks(MAX_OPS_PER_TX) {
            self.mutate(chunk.to_vec(), cx);
        }
    }

    /// Mark every unread notification of the user read in one transaction ("Mark all as read").
    pub(crate) fn mark_all_notifications_read(&mut self, cx: &mut Context<Self>) {
        let me = self.me;
        let now = display_now_ms();
        let ids: Vec<Uuid> = self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Notification, "user_id", me)
                .filter(|r| r.get("read_at").is_some_and(Value::is_null))
                .map(|r| r.id)
                .collect()
        });
        let ops: Vec<Op> = ids
            .iter()
            .map(|id| {
                let mut f = Fields::new();
                f.insert("read_at".into(), Value::Int(now));
                Op::Update {
                    model: ModelKind::Notification,
                    id: *id,
                    fields: f,
                }
            })
            .collect();
        for chunk in ops.chunks(MAX_OPS_PER_TX) {
            self.mutate(chunk.to_vec(), cx);
        }
    }
}
