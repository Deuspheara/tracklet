//! GitHub links when an issue changes team: a move deletes the issue and inserts its copy, and
//! only the server may write links, so it carries them over.
//! Owns: `Work::{git_links_of, carry_link}`. Entry points: the move handling of `reactions.rs`.
//! Not allowed: deciding what links exist (the server's GitHub integration does).
use super::{Reject, Work};
use model::*;
use protocol::Action;
use uuid::Uuid;

impl Work<'_> {
    /// Every GitHub link of an issue.
    pub(super) async fn git_links_of(&mut self, issue: Uuid) -> Result<Vec<Row>, Reject> {
        Ok(self.tx.find(ModelKind::GitLink, "issue_id", issue).await?)
    }

    /// Write `old`, a link of a removed issue, again on `issue` of `team`.
    pub(super) async fn carry_link(
        &mut self,
        old: Row,
        issue: Uuid,
        team: Uuid,
    ) -> Result<(), Reject> {
        let Some(source) = old.id_field("source_id") else {
            return Ok(());
        };
        let id = git_link_id(issue, source);
        if self.tx.get(ModelKind::GitLink, id).await?.is_some() {
            return Ok(());
        }
        let mut f = old.fields.clone();
        f.insert("id".into(), Value::Id(id));
        f.insert("issue_id".into(), Value::Id(issue));
        f.insert("team_id".into(), Value::Id(team));
        let mut row = Row::new(ModelKind::GitLink, id, f.clone());
        row.groups = vec![team];
        self.tx.put(row).await?;
        self.draft(
            ModelKind::GitLink,
            id,
            Action::Insert,
            f,
            vec![team],
            vec![],
        );
        Ok(())
    }
}
