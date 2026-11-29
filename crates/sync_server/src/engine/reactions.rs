//! Server side effects of reactions: the author's notification, bringing back the reactions of a
//! restored comment, and keeping an issue's reactions when it changes team.
//!
//! One notification per (recipient, target): further reactions update it, and it goes away with
//! the last reaction of somebody else, with its comment and with its issue. A deleted comment's
//! reactions are kept aside (like its text, `restore.rs`) and return when its author restores it.
//! A move is a delete of an issue plus an insert of the same title in another team, in one
//! transaction: the reactions on the old issue (and its GitHub links, `git_links.rs`) are written
//! again on the new one.
//! Owns: `Moves`, `Work::{notify_reaction, reaction_removed, kept_reactions, restore_reactions,
//! before_delete, after_delete, carry_reactions}`.
//! Not allowed: permission decisions (`authz`); nothing here writes a row a client asked for.
use super::{Reject, Work};
use model::*;
use protocol::Action;
use uuid::Uuid;

/// Field of a buried comment listing the reactions buried with it.
const KEPT: &str = "kept_reactions";

/// What one transaction created and removed that may add up to a move between teams.
#[derive(Default)]
pub(super) struct Moves {
    /// Issues inserted by this transaction.
    pub(super) inserted: Vec<Row>,
    /// Issues it deleted, with the reactions each had on itself and its GitHub links.
    removed: Vec<(Row, Vec<Row>)>,
}

fn plain(row: &Row, field: &str) -> String {
    match row.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b),
        _ => String::new(),
    }
}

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
        if to == actor || !self.can_notify(to, Some(issue)).await? {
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
            ModelKind::Issue if top => {
                let mut carried = self.reactions_on(row.id, None).await?;
                carried.extend(self.git_links_of(row.id).await?);
                self.moves.removed.push((row.clone(), carried));
            }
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

    /// Once every op ran: give each moved issue the reactions of the one it replaces.
    pub(super) async fn carry_reactions(&mut self) -> Result<(), Reject> {
        let mut moves = std::mem::take(&mut self.moves);
        for (old, carried) in moves.removed {
            let same = |new: &&Row| {
                new.id_field("team_id") != old.id_field("team_id")
                    && new.str("title") == old.str("title")
            };
            let text = plain(&old, "description");
            let found = moves
                .inserted
                .iter()
                .filter(same)
                .find(|n| plain(n, "description") == text)
                .or_else(|| moves.inserted.iter().find(same))
                .map(|n| n.id);
            let Some(at) = moves.inserted.iter().position(|n| Some(n.id) == found) else {
                continue;
            };
            let new = moves.inserted.remove(at);
            let (Some(team), true) = (
                new.id_field("team_id"),
                self.tx.get(ModelKind::Issue, new.id).await?.is_some(),
            ) else {
                continue;
            };
            for r in carried {
                if r.model == ModelKind::GitLink {
                    self.carry_link(r, new.id, team).await?;
                    continue;
                }
                let Some(user) = r.id_field("user_id") else {
                    continue;
                };
                let id = reaction_id(user, new.id, None, r.str("emoji"));
                let mut f = r.fields.clone();
                f.insert("id".into(), Value::Id(id));
                f.insert("issue_id".into(), Value::Id(new.id));
                f.insert("team_id".into(), Value::Id(team));
                let mut row = Row::new(ModelKind::Reaction, id, f);
                row.groups = vec![team];
                self.write_reaction(row).await?;
            }
        }
        Ok(())
    }
}
