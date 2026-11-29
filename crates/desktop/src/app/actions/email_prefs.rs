//! Which notifications reach me by email (my synced `EmailPrefs` row; the server sends them).
//! Owns: `Tracklet::{email_prefs, set_email_prefs}`. Entry points: Settings, Notifications.
//! Not allowed: rendering.
use crate::app::Tracklet;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;

impl Tracklet {
    /// My mail preferences; switched off while I have none.
    pub(crate) fn email_prefs(&self) -> EmailPrefs {
        let id = email_prefs_id(self.me);
        let (stored, workspace) = self.sync.read(|c| {
            let row = c.pool.get(ModelKind::EmailPrefs, id);
            (
                row.and_then(|r| r.to_entity::<EmailPrefs>()),
                c.workspace_id,
            )
        });
        stored.unwrap_or(EmailPrefs {
            id,
            user_id: self.me,
            queue_id: workspace,
            enabled: false,
            digest: true,
            kinds: EMAIL_KINDS_DEFAULT,
        })
    }

    pub(crate) fn set_email_prefs(
        &mut self,
        change: impl FnOnce(&mut EmailPrefs),
        cx: &mut Context<Self>,
    ) {
        let (model, id) = (ModelKind::EmailPrefs, email_prefs_id(self.me));
        let exists = self.sync.read(|c| c.pool.get(model, id).is_some());
        let mut prefs = self.email_prefs();
        change(&mut prefs);
        let mut fields = prefs.to_fields();
        let op = if exists {
            fields.retain(|name, _| matches!(name.as_str(), "enabled" | "digest" | "kinds"));
            Op::Update { model, id, fields }
        } else {
            Op::Insert { model, id, fields }
        };
        self.mutate(vec![op], cx);
        cx.notify();
    }
}
