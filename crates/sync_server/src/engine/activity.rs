//! When each issue last changed and since when it has had its status (`IssueActivity`), kept by
//! the server: issue rows carry no update time, and history is only loaded issue by issue.
//!
//! A change is: an edited field (not the manual order), edited description, an archive, and a
//! comment, file, relation, milestone or pull request link added, edited or removed. Reactions
//! are not. Typing is saved every few moments, so text edits move the time at most once a minute.
//! An issue nothing has happened to since it was made has no row: its times are its creation.
//! Owns: `Work::note_insert` / `note_update` / `note_text` / `note_delete` / `touch_issue` and
//! `Engine::backfill_activity`. Entry points: the pipeline, and the server once at start.
//! Not allowed: role checks (clients cannot write these rows, see `authz`).
use super::{Engine, EngineError, Reject, Work};
use model::*;
use protocol::{Action, SyncAction};
use std::collections::HashMap;
use uuid::Uuid;

/// How far the time has to move before a text edit writes it again.
pub(super) const TEXT_STEP_MS: i64 = 60_000;

/// The issues `row` is about, for rows whose coming and going counts as a change to them.
fn about(row: &Row) -> [Option<Uuid>; 2] {
    use ModelKind as K;
    match row.model {
        K::Comment | K::Attachment | K::IssueMilestone | K::GitLink | K::ExternalLink => {
            [row.id_field("issue_id"), None]
        }
        K::IssueRelation => [row.id_field("issue_id"), row.id_field("related_issue_id")],
        _ => [None, None],
    }
}

fn activity_row(issue: &Row, updated_at: i64, state_since: i64) -> Row {
    let id = issue_activity_id(issue.id);
    let fields = IssueActivity {
        id,
        team_id: issue.id_field("team_id").unwrap_or_default(),
        issue_id: issue.id,
        updated_at,
        state_since,
    }
    .to_fields();
    let mut row = Row::new(ModelKind::IssueActivity, id, fields);
    row.groups.clone_from(&issue.groups);
    row
}

impl Work<'_> {
    /// Write the activity of `issue`: it changed now; `moved` says its status did too.
    /// `coalesce` skips a write that would move the time by less than `TEXT_STEP_MS`.
    async fn record_activity(
        &mut self,
        issue: &Row,
        moved: bool,
        coalesce: bool,
    ) -> Result<(), Reject> {
        let id = issue_activity_id(issue.id);
        let Some(old) = self.tx.get(ModelKind::IssueActivity, id).await? else {
            let created = issue.int("created_at").min(self.ts);
            let since = if moved { self.ts } else { created };
            let row = activity_row(issue, self.ts, since);
            return self.put_activity(row).await;
        };
        if coalesce && !moved && self.ts - old.int("updated_at") < TEXT_STEP_MS {
            return Ok(());
        }
        let mut diff = Fields::new();
        if old.int("updated_at") != self.ts {
            diff.insert("updated_at".into(), Value::Int(self.ts));
        }
        if moved && old.int("state_since") != self.ts {
            diff.insert("state_since".into(), Value::Int(self.ts));
        }
        if diff.is_empty() {
            return Ok(());
        }
        let mut new = old;
        new.fields.extend(diff.clone());
        let groups = new.groups.clone();
        self.tx.put(new).await?;
        self.draft(
            ModelKind::IssueActivity,
            id,
            Action::Update,
            diff,
            groups,
            vec![],
        );
        Ok(())
    }

    async fn put_activity(&mut self, row: Row) -> Result<(), Reject> {
        self.tx.put(row.clone()).await?;
        self.draft(
            ModelKind::IssueActivity,
            row.id,
            Action::Insert,
            row.fields,
            row.groups,
            vec![],
        );
        Ok(())
    }

    /// Something about issue `id` changed (a no-op when the issue is gone).
    pub(super) async fn touch_issue(&mut self, id: Uuid, coalesce: bool) -> Result<(), Reject> {
        match self.tx.get(ModelKind::Issue, id).await? {
            Some(issue) => self.record_activity(&issue, false, coalesce).await,
            None => Ok(()),
        }
    }

    /// After `issue` arrived from another team: it changed now, its status with it.
    pub(super) async fn note_move(&mut self, issue: &Row) -> Result<(), Reject> {
        self.record_activity(issue, true, false).await
    }

    /// After `row` was inserted.
    pub(super) async fn note_insert(&mut self, row: &Row) -> Result<(), Reject> {
        // A new issue has no row: it counts from its creation (`Activity::of` in the app).
        for issue in about(row).into_iter().flatten() {
            self.touch_issue(issue, false).await?;
        }
        Ok(())
    }

    /// After the fields in `diff` of `row` changed.
    pub(super) async fn note_update(&mut self, row: &Row, diff: &Fields) -> Result<(), Reject> {
        if row.model == ModelKind::Issue {
            if diff.keys().all(|k| k == "sort_key") {
                return Ok(());
            }
            return self
                .record_activity(row, diff.contains_key("state_id"), false)
                .await;
        }
        for issue in about(row).into_iter().flatten() {
            self.touch_issue(issue, false).await?;
        }
        Ok(())
    }

    /// After the text of an issue or of one of its comments changed. Maintenance that rewrites
    /// stored text (`--format-markdown`) is not a change anybody made.
    pub(super) async fn note_text(&mut self, issue: Option<Uuid>) -> Result<(), Reject> {
        match issue {
            Some(issue) if !self.p.system => self.touch_issue(issue, true).await,
            _ => Ok(()),
        }
    }

    /// After `row` was deleted by name (not along with its issue).
    pub(super) async fn note_delete(&mut self, row: &Row) -> Result<(), Reject> {
        for issue in about(row).into_iter().flatten() {
            self.touch_issue(issue, false).await?;
        }
        Ok(())
    }
}

/// The rows missing for issues that changed after they were made, read from their history,
/// comments, files and pull request links.
fn missing(rows: &[Row]) -> Vec<Row> {
    // Per issue: the latest change of any kind, and the latest change of status.
    let mut latest: HashMap<Uuid, (i64, i64)> = HashMap::new();
    for r in rows {
        use ModelKind as K;
        if !matches!(
            r.model,
            K::IssueHistory | K::Comment | K::Attachment | K::GitLink | K::ExternalLink
        ) {
            continue;
        }
        let Some(issue) = r.id_field("issue_id") else {
            continue;
        };
        let at = r.int("created_at");
        let seen = latest.entry(issue).or_default();
        seen.0 = seen.0.max(at);
        if r.model == K::IssueHistory && r.str("field") == "state_id" {
            seen.1 = seen.1.max(at);
        }
    }
    let have: std::collections::HashSet<Uuid> = rows
        .iter()
        .filter(|r| r.model == ModelKind::IssueActivity)
        .map(|r| r.id)
        .collect();
    rows.iter()
        .filter(|r| r.model == ModelKind::Issue && !have.contains(&issue_activity_id(r.id)))
        .filter_map(|issue| {
            let created = issue.int("created_at");
            let &(changed, moved) = latest.get(&issue.id)?;
            // Nothing since its creation: the absence of a row already says that.
            (changed > created).then(|| activity_row(issue, changed, moved.max(created)))
        })
        .collect()
}

impl Engine {
    /// Write the missing rows of `ws` and tell the clients. Returns how many were written; a
    /// second run writes none.
    pub async fn backfill_activity(&self, ws: Uuid) -> Result<usize, EngineError> {
        let mut st = self.store.begin(ws).await?;
        let last = st.lock().await?;
        let rows = missing(&st.all().await?);
        if rows.is_empty() {
            return Ok(0);
        }
        let (tx_id, ts) = (Uuid::now_v7(), self.clock.now_ms());
        let mut actions = Vec::with_capacity(rows.len());
        for (i, row) in rows.into_iter().enumerate() {
            st.put(row.clone()).await?;
            actions.push(SyncAction {
                sync_id: last + i as i64 + 1,
                model: row.model,
                model_id: row.id,
                action: Action::Insert,
                data: row.fields,
                groups: row.groups,
                row_groups: vec![],
                tx_id,
                actor_id: Uuid::nil(),
                ts,
            });
        }
        let written = actions.len();
        st.append(actions.clone()).await?;
        st.commit().await?;
        self.announce(ws, last, &actions).await;
        Ok(written)
    }
}
