//! Marking an issue as a duplicate hands its files to the original; removing the mark (or deleting
//! the original) gives them back. A file's home is the issue it was uploaded to, which its storage
//! key names (`attachment_key_prefix`); where it is listed follows the home's duplicate marks.
//! Nothing else of the duplicate moves, and no client action is needed, so undo works from any app.
//! Owns: `Work::duplicate_added`, `duplicate_removed`, `return_borrowed`. Entry points: `insert`
//! and `delete` of the pipeline.
//! Not allowed: role checks (whoever may write the relation may cause the move).
use super::{Reject, Work};
use model::*;
use protocol::Action;
use uuid::Uuid;

/// Marks followed from one issue before giving up (also what breaks a cycle).
const CHAIN: usize = 16;

fn is_duplicate_mark(row: &Row) -> bool {
    row.model == ModelKind::IssueRelation && row.int("kind") == RELATION_DUPLICATE
}

impl Work<'_> {
    /// Where the files of `home` belong now: the end of its chain of originals.
    async fn rightful(&mut self, home: Uuid) -> Result<Uuid, Reject> {
        let mut at = home;
        let mut seen = vec![home];
        while seen.len() <= CHAIN {
            let marks = self
                .tx
                .find(ModelKind::IssueRelation, "issue_id", at)
                .await?;
            let next = marks
                .iter()
                .filter(|r| is_duplicate_mark(r))
                .min_by_key(|r| r.id)
                .and_then(|r| r.id_field("related_issue_id"));
            match next {
                Some(n) if !seen.contains(&n) => {
                    seen.push(n);
                    at = n;
                }
                _ => break,
            }
        }
        Ok(at)
    }

    /// List `file` under issue `to` (nothing happens when that issue is gone).
    async fn move_file(&mut self, file: Row, to: Uuid) -> Result<(), Reject> {
        if file.id_field("issue_id") == Some(to) {
            return Ok(());
        }
        let Some(issue) = self.tx.get(ModelKind::Issue, to).await? else {
            return Ok(());
        };
        let mut moved = file.clone();
        let mut diff = Fields::new();
        diff.insert("issue_id".into(), Value::Id(to));
        if let Some(team) = issue.get("team_id") {
            diff.insert("team_id".into(), team.clone());
        }
        moved.fields.extend(diff.clone());
        moved.groups = groups_for(moved.model, self.ws, moved.id, &moved.fields);
        self.tx.put(moved.clone()).await?;
        if moved.groups == file.groups {
            self.draft(
                moved.model,
                moved.id,
                Action::Update,
                diff,
                moved.groups,
                vec![],
            );
        } else {
            // Another team's issue: the old audience loses the file, the new one receives it.
            self.draft(
                file.model,
                file.id,
                Action::Delete,
                Default::default(),
                file.groups,
                vec![],
            );
            self.draft(
                moved.model,
                moved.id,
                Action::Insert,
                moved.fields,
                moved.groups,
                vec![],
            );
        }
        Ok(())
    }

    /// Put each file listed under `issue` where it now belongs.
    pub(super) async fn settle_files(&mut self, issue: Uuid) -> Result<(), Reject> {
        let files = self
            .tx
            .find(ModelKind::Attachment, "issue_id", issue)
            .await?;
        for file in files {
            let home = match attachment_home(self.ws, file.str("s3_key")) {
                Some(home) if self.tx.get(ModelKind::Issue, home).await?.is_some() => home,
                // The issue it was uploaded to is gone (it moved): it belongs where it is.
                _ => issue,
            };
            let to = self.rightful(home).await?;
            self.move_file(file, to).await?;
        }
        Ok(())
    }

    /// After a relation was inserted.
    pub(super) async fn duplicate_added(&mut self, mark: &Row) -> Result<(), Reject> {
        match mark.id_field("issue_id") {
            Some(duplicate) if is_duplicate_mark(mark) => self.settle_files(duplicate).await,
            _ => Ok(()),
        }
    }

    /// After a relation was removed by name (not along with one of its issues).
    pub(super) async fn duplicate_removed(&mut self, mark: &Row) -> Result<(), Reject> {
        match mark.id_field("related_issue_id") {
            Some(original) if is_duplicate_mark(mark) => {
                let holder = self.rightful(original).await?;
                self.settle_files(holder).await
            }
            _ => Ok(()),
        }
    }

    /// Before `issue` is deleted: files it only holds for a duplicate go back to their home,
    /// instead of being deleted with it.
    pub(super) async fn return_borrowed(&mut self, issue: Uuid) -> Result<(), Reject> {
        let files = self
            .tx
            .find(ModelKind::Attachment, "issue_id", issue)
            .await?;
        for file in files {
            if let Some(home) = attachment_home(self.ws, file.str("s3_key"))
                && home != issue
            {
                self.move_file(file, home).await?;
            }
        }
        Ok(())
    }
}
