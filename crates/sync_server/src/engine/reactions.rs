//! Server side effects of reactions: the author's notification and bringing back the reactions
//! of a restored comment.
//!
//! One notification per (recipient, target): further reactions update it, and it goes away with
//! the last reaction of somebody else, with its comment and with its issue. A deleted comment's
//! reactions are kept aside (like its text, `restore.rs`) and return when its author restores it.
//! A move to another team carries them along (`moves.rs`).
//! Owns: `Work::{notify_reaction, reaction_removed, kept_reactions, restore_reactions,
//! before_delete, after_delete}`.
//! Not allowed: permission decisions (`authz`); nothing here writes a row a client asked for.
use super::{Reject, Work};
use model::*;
use protocol::Action;
use uuid::Uuid;

/// Field of a buried comment listing the reactions buried with it.
const KEPT: &str = "kept_reactions";

impl Work<'_> {
    /// Who wrote what was reacted to: the comment's author, else the issue's creator.
    async fn target_author(
        &mut self,
        issue: Uuid,
        comment: Option<Uuid>,
    ) -> Result<Option<Uuid>, Reject> {
        Ok(match comment {
            Some(c) => self
                .tx
                .get(ModelKind::Comment, c)
                .await?
                .and_then(|r| r.id_field("author_id")),
            None => self
                .tx
                .get(ModelKind::Issue, issue)
                .await?
                .and_then(|r| r.id_field("creator_id")),
        })
    }

    /// Every reaction on the issue itself, or on one comment.
    async fn reactions_on(
        &mut self,
        issue: Uuid,
        comment: Option<Uuid>,
    ) -> Result<Vec<Row>, Reject> {
        let mut rows = match comment {
            Some(c) => self.tx.find(ModelKind::Reaction, "comment_id", c).await?,
            None => self.tx.find(ModelKind::Reaction, "issue_id", issue).await?,
        };
        rows.retain(|r| r.id_field("comment_id") == comment);
        rows.sort_by_key(|r| (r.int("created_at"), r.id));
        Ok(rows)
    }

    /// Tell the author about a new reaction. Quiet when it is their own, when this person had
    /// already reacted there, or when they are the person the notification already names.
    pub(super) async fn notify_reaction(&mut self, r: &Row) -> Result<(), Reject> {
        let (Some(actor), Some(issue)) = (r.id_field("user_id"), r.id_field("issue_id")) else {
            return Ok(());
        };
        let comment = r.id_field("comment_id");
        if self.p.system {
            return Ok(());
        }
        let Some(to) = self.target_author(issue, comment).await? else {
            return Ok(());
        };
        if to == actor
            || !self.can_notify(to, Some(issue)).await?
            || self.blocked_the_actor(to).await?
        {
            return Ok(());
        }
        let on_target = self.reactions_on(issue, comment).await?;
        if on_target
            .iter()
            .any(|o| o.id != r.id && o.id_field("user_id") == Some(actor))
        {
            return Ok(());
        }
        let id = reaction_notification_id(to, issue, comment);
        let Some(old) = self.tx.get(ModelKind::Notification, id).await? else {
            return self
                .insert_notification(id, to, NOTIFICATION_REACTION, Some(issue))
                .await;
        };
        if old.id_field("actor_id") == Some(actor) {
            return Ok(());
        }
        let mut f = Fields::new();
        f.insert("actor_id".into(), Value::Id(actor));
        f.insert("created_at".into(), Value::Int(self.ts));
        f.insert("read_at".into(), Value::Null);
        self.update_notice(old, f).await?;
        // News again: bring it back to the inbox if it had been archived.
        let state = notification_state_id(id);
        if let Some(s) = self.tx.get(ModelKind::NotificationState, state).await?
            && s.get("archived_at").is_some_and(|v| !v.is_null())
        {
            let mut f = Fields::new();
            f.insert("archived_at".into(), Value::Null);
            self.detach(&s, f).await?;
        }
        Ok(())
    }

    async fn update_notice(&mut self, old: Row, mut f: Fields) -> Result<(), Reject> {
        // Peers that predate reaction notifications drop actions by their kind.
        f.insert("kind".into(), Value::Int(NOTIFICATION_REACTION));
        self.detach(&old, f).await
    }

    async fn retract_notice(&mut self, id: Uuid) -> Result<(), Reject> {
        self.delete(
            ModelKind::NotificationState,
            notification_state_id(id),
            false,
        )
        .await?;
        self.delete(ModelKind::Notification, id, false).await
    }

    /// A reaction was taken back: drop the notification with the last one, or stop naming the
    /// person who left.
    async fn reaction_removed(&mut self, r: &Row) -> Result<(), Reject> {
        let (Some(actor), Some(issue)) = (r.id_field("user_id"), r.id_field("issue_id")) else {
            return Ok(());
        };
        let comment = r.id_field("comment_id");
        let Some(to) = self.target_author(issue, comment).await? else {
            return Ok(());
        };
        let id = reaction_notification_id(to, issue, comment);
        let Some(notice) = self.tx.get(ModelKind::Notification, id).await? else {
            return Ok(());
        };
        let mut left = self.reactions_on(issue, comment).await?;
        left.retain(|o| o.id_field("user_id") != Some(to));
        let Some(latest) = left.last().and_then(|o| o.id_field("user_id")) else {
            return self.retract_notice(id).await;
        };
        if notice.id_field("actor_id") == Some(actor)
            && !left.iter().any(|o| o.id_field("user_id") == Some(actor))
        {
            let mut f = Fields::new();
            f.insert("actor_id".into(), Value::Id(latest));
            self.update_notice(notice, f).await?;
        }
        Ok(())
    }

    /// Run before a row is removed: remember what the delete's cascade is about to take. `row`
    /// is the copy `restore.rs` keeps aside.
    pub(super) async fn before_delete(&mut self, row: &mut Row, top: bool) -> Result<(), Reject> {
        match row.model {
            ModelKind::Comment => {
                let Some(issue) = row.id_field("issue_id") else {
                    return Ok(());
                };
                let reactions = self.reactions_on(issue, Some(row.id)).await?;
                let ids: Vec<Uuid> = reactions.iter().map(|r| r.id).collect();
                for r in reactions {
                    self.tx.bury(r).await?;
                }
                if !ids.is_empty() {
                    row.fields.insert(KEPT.into(), Value::Ids(ids));
                }
            }
            ModelKind::Issue if top => self.remember_move(row).await?,
            _ => {}
        }
        Ok(())
    }

    /// Run after a row was removed: notifications that spoke about it.
    pub(super) async fn after_delete(&mut self, row: &Row, top: bool) -> Result<(), Reject> {
        match row.model {
            ModelKind::Reaction if top => self.reaction_removed(row).await?,
            ModelKind::Comment => {
                if let (Some(to), Some(issue)) =
                    (row.id_field("author_id"), row.id_field("issue_id"))
                {
                    self.retract_notice(reaction_notification_id(to, issue, Some(row.id)))
                        .await?;
                }
            }
            ModelKind::Issue => {
                if let Some(to) = row.id_field("creator_id") {
                    self.retract_notice(reaction_notification_id(to, row.id, None))
                        .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The reactions waiting for a comment about to be inserted: only when it is the deleted one
    /// coming back (same issue, team and author). Call before `revive` consumes the buried copy.
    pub(super) async fn kept_reactions(
        &mut self,
        model: ModelKind,
        id: Uuid,
        fields: &Fields,
    ) -> Result<Vec<Uuid>, Reject> {
        if model != ModelKind::Comment {
            return Ok(vec![]);
        }
        let Some(buried) = self.tx.buried(model, id).await? else {
            return Ok(vec![]);
        };
        let same = ["team_id", "issue_id", "author_id"]
            .iter()
            .all(|k| buried.fields.get(*k) == fields.get(*k));
        Ok(if same {
            buried.ids(KEPT).to_vec()
        } else {
            vec![]
        })
    }

    /// Bring back everyone's reactions on a restored comment, exactly as they were.
    pub(super) async fn restore_reactions(
        &mut self,
        comment: &Row,
        ids: Vec<Uuid>,
    ) -> Result<(), Reject> {
        for id in ids {
            let Some(row) = self.tx.buried(ModelKind::Reaction, id).await? else {
                continue;
            };
            self.tx.unbury(ModelKind::Reaction, id).await?;
            if row.id_field("comment_id") != Some(comment.id)
                || row.id_field("issue_id") != comment.id_field("issue_id")
            {
                continue;
            }
            self.write_reaction(row).await?;
        }
        Ok(())
    }

    /// Write a reaction on its author's behalf, unless they are gone or it is already there.
    async fn write_reaction(&mut self, row: Row) -> Result<(), Reject> {
        let Some(user) = row.id_field("user_id") else {
            return Ok(());
        };
        if self.tx.get(ModelKind::User, user).await?.is_none()
            || self.tx.get(ModelKind::Reaction, row.id).await?.is_some()
        {
            return Ok(());
        }
        let (id, fields, groups) = (row.id, row.fields.clone(), row.groups.clone());
        self.tx.put(row).await?;
        self.draft(
            ModelKind::Reaction,
            id,
            Action::Insert,
            fields,
            groups,
            vec![],
        );
        Ok(())
    }
}
