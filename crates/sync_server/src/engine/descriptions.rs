//! The history of issue descriptions (TRK-209): a version for each stretch of somebody's edits,
//! as markdown, the latest `DESCRIPTION_VERSIONS_KEPT` of them.
//!
//! Owns: `Work::note_description`. Entry point: `loro` of the pipeline, after an issue's
//! description changed.
//! Not allowed: role checks (`authz`): versions are written by the server, never by a client.
use super::documents::VERSION_GAP_MS;
use super::{Reject, Work};
use model::*;
use protocol::Action;

impl Work<'_> {
    /// Called after the description of `issue` changed from `before` (its rich text).
    pub(super) async fn note_description(
        &mut self,
        issue: &Row,
        before: &[u8],
    ) -> Result<(), Reject> {
        let text = match issue.get("description") {
            Some(Value::Bytes(b)) => markdown::markdown_of(b),
            _ => String::new(),
        };
        let mut versions = self
            .tx
            .find(ModelKind::IssueDescriptionVersion, "issue_id", issue.id)
            .await?;
        versions.sort_by_key(|v| (v.int("created_at"), v.id));
        // An issue edited for the first time keeps what it said before, as its author wrote it.
        let mut kept_before = false;
        if versions.is_empty() {
            let was = markdown::markdown_of(before);
            if was == text {
                return Ok(());
            }
            if !was.is_empty() {
                let author = issue.id_field("creator_id").unwrap_or(self.p.user_id);
                let at = issue.int("created_at");
                versions.push(self.add_version(issue, author, was, at).await?);
                kept_before = true;
            }
        }
        let latest = versions.last();
        if latest.is_some_and(|v| v.str("text") == text) {
            return Ok(());
        }
        let going_on = latest.filter(|v| {
            v.id_field("author_id") == Some(self.p.user_id)
                && self.ts - v.int("created_at") < VERSION_GAP_MS
                // The version kept from before the first edit is not anyone's stretch.
                && !kept_before
        });
        if let Some(version) = going_on {
            let fields = Fields::from([
                ("text".to_string(), Value::Str(text)),
                ("updated_at".to_string(), Value::Int(self.ts)),
            ]);
            let mut row = version.clone();
            row.fields.extend(fields.clone());
            let (id, groups) = (row.id, row.groups.clone());
            self.tx.put(row).await?;
            self.draft(
                ModelKind::IssueDescriptionVersion,
                id,
                Action::Update,
                fields,
                groups,
                vec![],
            );
            return Ok(());
        }
        let ts = self.ts;
        let added = self.add_version(issue, self.p.user_id, text, ts).await?;
        versions.push(added);
        let over = versions.len().saturating_sub(DESCRIPTION_VERSIONS_KEPT);
        for old in versions.iter().take(over) {
            self.delete(ModelKind::IssueDescriptionVersion, old.id, false)
                .await?;
        }
        Ok(())
    }

    async fn add_version(
        &mut self,
        issue: &Row,
        author: Uuid,
        text: String,
        at: i64,
    ) -> Result<Row, Reject> {
        let id = self.derived_id();
        let team = issue.id_field("team_id").unwrap_or_default();
        let row = IssueDescriptionVersion {
            id,
            team_id: team,
            issue_id: issue.id,
            author_id: author,
            text,
            created_at: at,
            updated_at: at,
        };
        let fields = row.to_fields();
        let mut row = Row::new(ModelKind::IssueDescriptionVersion, id, fields.clone());
        row.groups.clone_from(&issue.groups);
        self.tx.put(row.clone()).await?;
        self.draft(
            ModelKind::IssueDescriptionVersion,
            id,
            Action::Insert,
            fields,
            issue.groups.clone(),
            vec![],
        );
        Ok(row)
    }
}
