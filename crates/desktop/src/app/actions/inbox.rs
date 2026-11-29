//! Inbox: mark notifications read.
//! Owns: `impl Tracklet` methods for this concern. Entry points: mark_read.
use crate::app::Tracklet;
use gpui::Context;
use model::*;
use protocol::Op;
use sync_client::runtime::now_ms;
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    pub fn mark_read(&mut self, notif: Uuid, cx: &mut Context<Self>) {
        let unread = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Notification, notif)
                .is_some_and(|r| r.get("read_at").is_some_and(Value::is_null))
        });
        if unread {
            let mut f = Fields::new();
            f.insert("read_at".into(), Value::Int(now_ms()));
            // Showing a notification is not an edit: Cmd-Z must not land on it.
            let op = Op::Update {
                model: ModelKind::Notification,
                id: notif,
                fields: f,
            };
            if let Err(e) = self
                .sync
                .with_core(|c| c.mutate_untracked(vec![op], now_ms()))
            {
                self.toasts.push((e.to_string(), Instant::now()));
            }
            self.after_local(cx);
        }
    }
}
