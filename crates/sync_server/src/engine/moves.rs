//! Moving an issue to another team. A move is a delete of an issue plus an insert of the same
//! title in another team, in one transaction; the delete's cascade would take what hangs off the
//! issue. The server writes it again on the copy: comments and the reactions on them, files,
//! history, reactions, the milestone, reminders and GitHub links, and who made the issue when.
//! Relations and sub-issues are the client's to re-point.
//! Comments, files and history keep their ids, so replies, images in text and links still work.
//! Owns: `Moves`, `Work::{remember_move, finish_moves}`. Entry points: `delete`, `insert` and
//! the end of the pipeline.
//! Not allowed: permission decisions (`authz` already allowed the delete and the insert), but
//! one: a move whose copy does not survive the transaction is a deletion, and answers to it.
use super::{Reject, Work};
use model::*;
use protocol::{Action, Op};
use uuid::Uuid;

/// What a move takes along, in the order it is written again.
const CARRIED: [ModelKind; 12] = [
    ModelKind::Comment,
    ModelKind::Reaction,
    ModelKind::Attachment,
    ModelKind::IssueHistory,
    ModelKind::IssueMilestone,
    ModelKind::GitLink,
    ModelKind::ExternalLink,
    ModelKind::Reminder,
    ModelKind::IssueWorkspace,
    ModelKind::IssueCheckpoint,
    ModelKind::IssueDescriptionVersion,
    ModelKind::IssueSubscription,
];

/// What one transaction created and removed that may add up to a move between teams.
#[derive(Default)]
pub(super) struct Moves {
    /// The transaction inserts an issue, so a delete in it may be a move.
    possible: bool,
    /// Team and title of each issue the transaction creates and no delete has matched yet.
    arriving: Vec<(Uuid, String)>,
    /// Issues inserted by this transaction.
    pub(super) inserted: Vec<Row>,
    /// Issues it deleted, each with the rows that hung off it.
    removed: Vec<(Row, Vec<Row>)>,
}

impl Moves {
    pub(super) fn of(ops: &[Op]) -> Self {
        let possible = ops.iter().any(|op| {
            matches!(
                op,
                Op::Insert {
                    model: ModelKind::Issue,
                    ..
                }
            )
        });
        let arriving = ops
            .iter()
            .filter_map(|op| match op {
                Op::Insert {
                    model: ModelKind::Issue,
                    fields,
                    ..
                } => Some((
                    fields.get("team_id")?.as_id()?,
                    fields.get("title")?.as_str()?.to_string(),
                )),
                _ => None,
            })
            .collect();
        Moves {
            possible,
            arriving,
            ..Moves::default()
        }
    }

    /// Whether deleting `issue` is half of a move: the same transaction writes it in another
    /// team. One copy answers for one delete.
    pub(super) fn claim(&mut self, issue: &Row) -> bool {
        let found = self.arriving.iter().position(|(team, title)| {
            issue.id_field("team_id") != Some(*team) && issue.str("title") == title
        });
        found.map(|at| self.arriving.remove(at)).is_some()
    }
}

fn plain(row: &Row, field: &str) -> String {
    match row.get(field) {
        Some(Value::Bytes(b)) => richtext::to_plain(b),
        _ => String::new(),
    }
}

impl Work<'_> {
    /// Before an issue is deleted by name: note what its cascade is about to take.
    pub(super) async fn remember_move(&mut self, issue: &Row) -> Result<(), Reject> {
        if !self.moves.possible {
            return Ok(());
        }
        let mut rows = vec![];
        for model in CARRIED {
            rows.extend(self.tx.find(model, "issue_id", issue.id).await?);
        }
        self.moves.removed.push((issue.clone(), rows));
        Ok(())
    }

    /// Once every op ran: give each moved issue what the one it replaces had.
    pub(super) async fn finish_moves(&mut self) -> Result<(), Reject> {
        let mut moves = std::mem::take(&mut self.moves);
        for (old, rows) in moves.removed {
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
                self.may_delete(&old).await?;
                continue;
            };
            let id = moves.inserted.remove(at).id;
            // As it is now: later ops may have changed or removed it.
            let Some(new) = self.tx.get(ModelKind::Issue, id).await? else {
                self.may_delete(&old).await?;
                continue;
            };
            let trash = issue_trash_id(id);
            if self.tx.get(ModelKind::IssueTrash, trash).await?.is_some() {
                self.may_delete(&old).await?;
            }
            let new = self.keep_origin(&old, new).await?;
            for row in rows {
                self.carry(&old, row, &new).await?;
            }
            // A moved duplicate's files belong to the original.
            self.settle_files(new.id).await?;
            self.note_move(&new).await?;
        }
        Ok(())
    }

    /// A move changes where an issue is, not who made it or when.
    async fn keep_origin(&mut self, old: &Row, mut new: Row) -> Result<Row, Reject> {
        let diff: Fields = ["creator_id", "created_at"]
            .into_iter()
            .filter_map(|name| {
                let was = old.get(name)?;
                (new.get(name) != Some(was)).then(|| (name.to_string(), was.clone()))
            })
            .collect();
        if !diff.is_empty() {
            self.detach(&new, diff.clone()).await?;
            new.fields.extend(diff);
        }
        Ok(new)
    }

    /// Write `row`, which hung off the removed issue `from`, on `to`.
    async fn carry(&mut self, from: &Row, row: Row, to: &Row) -> Result<(), Reject> {
        let (model, was) = (row.model, row.id);
        let Some(team) = to.id_field("team_id") else {
            return Ok(());
        };
        let user = row.id_field("user_id");
        let id = match model {
            ModelKind::Reaction => match user {
                Some(user) => {
                    reaction_id(user, to.id, row.id_field("comment_id"), row.str("emoji"))
                }
                None => return Ok(()),
            },
            ModelKind::GitLink => match row.id_field("source_id") {
                Some(source) => git_link_id(to.id, source),
                None => return Ok(()),
            },
            ModelKind::ExternalLink => match row.id_field("source_id") {
                Some(source) => external_link_id(to.id, source),
                None => return Ok(()),
            },
            ModelKind::IssueWorkspace => match user {
                Some(user) => issue_workspace_id(to.id, user),
                None => return Ok(()),
            },
            ModelKind::IssueCheckpoint => match user {
                Some(user) => issue_checkpoint_id(to.id, user),
                None => return Ok(()),
            },
            // A milestone belongs to a project: it follows only into the same one.
            ModelKind::IssueMilestone => {
                if from.id_field("project_id") != to.id_field("project_id") {
                    return Ok(());
                }
                issue_milestone_id(to.id)
            }
            // Both only for somebody who can still read the issue.
            ModelKind::IssueSubscription => match user {
                Some(user) if self.can_notify(user, Some(to.id)).await? => {
                    issue_subscription_id(user, to.id)
                }
                _ => return Ok(()),
            },
            ModelKind::Reminder => match user {
                Some(user) if self.can_notify(user, Some(to.id)).await? => reminder_id(user, to.id),
                _ => return Ok(()),
            },
            _ => was,
        };
        // Still there (a file that went back to a duplicate), or written by the client.
        if self.tx.get(model, id).await?.is_some() {
            return Ok(());
        }
        let mut fields = row.fields;
        fields.insert("id".into(), Value::Id(id));
        fields.insert("issue_id".into(), Value::Id(to.id));
        if meta(model).field("team_id").is_some() {
            fields.insert("team_id".into(), Value::Id(team));
        }
        // The copy the cascade kept aside is live again.
        self.tx.unbury(model, was).await?;
        let groups = groups_for(model, self.ws, id, &fields);
        let mut new = Row::new(model, id, fields.clone());
        new.groups.clone_from(&groups);
        self.tx.put(new).await?;
        self.draft(model, id, Action::Insert, fields, groups, vec![]);
        Ok(())
    }
}
