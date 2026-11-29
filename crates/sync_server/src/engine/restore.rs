//! Deleted rows that hold collaborative text are kept aside, so that undoing the delete brings
//! back what others wrote at the same time.
//!
//! A delete buries the row; a text update that arrives afterwards (an edit made concurrently
//! with the delete, or while offline) merges into the buried row instead of vanishing; inserting
//! the same row again merges the buried text into the inserted one. Nothing buried is ever
//! visible to a client: delete still wins until somebody restores.
//! Owns: `Work::bury`, `Work::edit_buried`, `Work::revive`. Entry points: `delete`, `loro` and
//! `insert` of the pipeline.
//! Not allowed: writing live rows or sync actions.
use super::{Reject, Work};
use crate::authz::{self, Kind};
use model::*;
use uuid::Uuid;

/// What has to match for an insert to count as restoring a buried row.
const IDENTITY: &[&str] = &["team_id", "issue_id", "author_id", "creator_id"];

fn rich_fields(model: ModelKind) -> impl Iterator<Item = &'static str> {
    meta(model)
        .fields
        .iter()
        .filter(|f| f.ty == FieldType::Loro)
        .map(|f| f.name)
}

fn bytes<'a>(fields: &'a Fields, name: &str) -> &'a [u8] {
    match fields.get(name) {
        Some(Value::Bytes(b)) => b,
        _ => &[],
    }
}

impl Work<'_> {
    /// Keep a row that is being deleted, if it holds text others may still be writing.
    pub(super) async fn bury(&mut self, row: &Row) -> Result<(), Reject> {
        if rich_fields(row.model).next().is_some() {
            self.tx.bury(row.clone()).await?;
        }
        Ok(())
    }

    /// A text update for a row that is gone: merged into the buried copy, under the same
    /// permission as on a live row. Unknown rows are ignored (delete wins).
    pub(super) async fn edit_buried(
        &mut self,
        model: ModelKind,
        id: Uuid,
        field: &str,
        update: &[u8],
    ) -> Result<(), Reject> {
        let Some(mut row) = self.tx.buried(model, id).await? else {
            return Ok(());
        };
        authz::can_write(
            self.p,
            Kind::Update,
            model,
            Some(&row),
            Some(&row),
            &row.groups,
            &row.groups,
        )?;
        let merged = richtext::merge(bytes(&row.fields, field), update);
        if merged.len() <= MAX_RICH_BYTES {
            row.fields.insert(field.to_string(), Value::Bytes(merged));
            self.tx.bury(row).await?;
        }
        Ok(())
    }

    /// An insert that passed every check: if it restores a buried row, give it the buried text
    /// too. Only the same row for the same audience counts, so reusing an id reveals nothing.
    pub(super) async fn revive(
        &mut self,
        model: ModelKind,
        id: Uuid,
        fields: &mut Fields,
        groups: &[Uuid],
    ) -> Result<(), Reject> {
        if rich_fields(model).next().is_none() {
            return Ok(());
        }
        let Some(buried) = self.tx.buried(model, id).await? else {
            return Ok(());
        };
        self.tx.unbury(model, id).await?;
        let same = buried.groups == groups
            && IDENTITY
                .iter()
                .all(|k| buried.fields.get(*k) == fields.get(*k));
        if !same {
            return Ok(());
        }
        for name in rich_fields(model) {
            let text = richtext::revive(bytes(&buried.fields, name), bytes(fields, name));
            if text.len() <= MAX_RICH_BYTES {
                fields.insert(name.to_string(), Value::Bytes(text));
            }
        }
        Ok(())
    }
}
