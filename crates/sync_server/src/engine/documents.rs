//! What the server does with documents: a version for each stretch of somebody's edits, and a
//! notification to those who follow one when another person starts changing or comments on it.
//! Owns: `Work::{note_document, document_row_added}`. Entry points: the write pipeline.
//! Not allowed: role checks (`authz`).
use super::{Reject, Work};
use crate::authz;
use model::*;
use protocol::Action;
use uuid::Uuid;

/// Edits by one person closer together than this are one version.
pub(super) const VERSION_GAP_MS: i64 = 10 * 60_000;

impl Work<'_> {
    /// Called after the title or text of document `id` changed.
    pub(super) async fn note_document(
        &mut self,
        id: Uuid,
        mentioned: &[richtext::Mention],
    ) -> Result<(), Reject> {
        let Some(doc) = self.tx.get(ModelKind::Document, id).await? else {
            return Ok(());
        };
        if doc.get("is_template") == Some(&Value::Bool(true)) {
            return Ok(());
        }
        for m in mentioned {
            if m.kind == richtext::MentionKind::User {
                self.notify_document(m.id, &doc).await?;
            }
        }
        let versions = self
            .tx
            .find(ModelKind::DocumentVersion, "document_id", id)
            .await?;
        let latest = versions
            .into_iter()
            .max_by_key(|v| (v.int("created_at"), v.id));
        let copied = |name: &str| {
            let value = doc.get(name).cloned().unwrap_or(Value::Null);
            (name.to_string(), value)
        };
        let fields = Fields::from([copied("title"), copied("content")]);
        let going_on = latest.as_ref().filter(|v| {
            v.id_field("author_id") == Some(self.p.user_id)
                && self.ts - v.int("created_at") < VERSION_GAP_MS
        });
        if let Some(version) = going_on {
            let mut row = version.clone();
            row.fields.extend(fields.clone());
            let (vid, groups) = (row.id, row.groups.clone());
            self.tx.put(row).await?;
            self.draft(
                ModelKind::DocumentVersion,
                vid,
                Action::Update,
                fields,
                groups,
                vec![],
            );
            return Ok(());
        }
        let vid = self.derived_id();
        let mut all = fields;
        all.insert("id".into(), Value::Id(vid));
        let team = doc.get("team_id").cloned().unwrap_or(Value::Null);
        all.insert("team_id".into(), team);
        all.insert("document_id".into(), Value::Id(id));
        all.insert("author_id".into(), Value::Id(self.p.user_id));
        all.insert("created_at".into(), Value::Int(self.ts));
        let mut row = Row::new(ModelKind::DocumentVersion, vid, all.clone());
        row.groups.clone_from(&doc.groups);
        let first = latest.is_none();
        self.tx.put(row).await?;
        self.draft(
            ModelKind::DocumentVersion,
            vid,
            Action::Insert,
            all,
            doc.groups.clone(),
            vec![],
        );
        if !first {
            self.notify_followers(&doc, None).await?;
        }
        Ok(())
    }

    pub(super) async fn document_row_added(&mut self, row: &Row) -> Result<(), Reject> {
        match row.model {
            ModelKind::Document => self.note_document(row.id, &[]).await,
            ModelKind::DocumentComment => {
                let Some(doc) = row.id_field("document_id") else {
                    return Ok(());
                };
                let Some(doc) = self.tx.get(ModelKind::Document, doc).await? else {
                    return Ok(());
                };
                // Whoever is answered hears of it, follower or not.
                let answered = match row.id_field("parent_id") {
                    Some(p) => self.tx.get(ModelKind::DocumentComment, p).await?,
                    None => None,
                };
                let answered = answered.and_then(|p| p.id_field("author_id"));
                if let Some(user) = answered {
                    self.notify_document(user, &doc).await?;
                }
                self.notify_followers(&doc, answered).await
            }
            _ => Ok(()),
        }
    }

    async fn notify_followers(&mut self, doc: &Row, but: Option<Uuid>) -> Result<(), Reject> {
        let followers = self
            .tx
            .find(ModelKind::DocumentSubscription, "document_id", doc.id)
            .await?;
        let mut users: Vec<Uuid> = followers
            .iter()
            .filter_map(|s| s.id_field("user_id"))
            .filter(|u| Some(*u) != but)
            .collect();
        users.sort_unstable();
        for user in users {
            self.notify_document(user, doc).await?;
        }
        Ok(())
    }

    /// Tell `user` about `doc`, unless it is their own doing or not theirs to read.
    async fn notify_document(&mut self, user: Uuid, doc: &Row) -> Result<(), Reject> {
        if self.p.system || user == self.p.user_id {
            return Ok(());
        }
        let memberships = self.tx.find(ModelKind::Membership, "user_id", user).await?;
        let (groups, role) = authz::groups_from_memberships(self.ws, user, &memberships);
        if role.is_none() || !doc.groups.iter().any(|g| groups.contains(g)) {
            return Ok(());
        }
        let id = self.derived_id();
        self.insert_notification(id, user, NOTIFICATION_DOCUMENT, Some(doc.id))
            .await
    }
}
