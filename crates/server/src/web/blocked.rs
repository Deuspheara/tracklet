//! What someone sees of the people they blocked (TRK-283): nothing those people wrote.
//!
//! Applied where the web API reads rows (`workspace`), so every screen, search and inbox answers
//! the same way, and apps built before blocking show a placeholder without a change. A comment, an
//! update, an issue and a document keep their place with their text replaced; reactions, files,
//! old versions and notifications are left out. The stored rows are never changed.
//! Owns: `Hidden`, the placeholders, `unwritable`. Depends on: `cache` (rows), `protocol::Op`.
//! Not allowed: permissions (`workspace` checks those first), writes.
use super::cache::{Entry, Key, Snapshot};
use model::*;
use protocol::Op;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};
use uuid::Uuid;

pub const COMMENT: &str = "Comment from someone you blocked";
pub const ISSUE: &str = "Issue from someone you blocked";
pub const DOCUMENT: &str = "Document from someone you blocked";
pub const UPDATE: &str = "Update from someone you blocked";

// Made once, so that a placeholder reads the same, version and all, every time.
static COMMENT_BODY: LazyLock<Vec<u8>> = LazyLock::new(|| richtext::from_plain(COMMENT));
static EMPTY_BODY: LazyLock<Vec<u8>> = LazyLock::new(|| richtext::from_plain(""));

/// The rows one person sees otherwise than they are kept, because of whom they blocked.
#[derive(Default)]
pub struct Hidden {
    /// `None`: left out. `Some`: shown as this instead.
    rows: HashMap<(ModelKind, Uuid), Option<Arc<Entry>>>,
}

impl Hidden {
    pub fn of(user: Uuid, snapshot: &Snapshot) -> Hidden {
        let people: HashSet<Uuid> = snapshot
            .matching(ModelKind::UserBlock, "user_id", Key::Id(user))
            .filter_map(|e| e.row.id_field("blocked_id"))
            .collect();
        let mut hidden = Hidden::default();
        for person in people {
            hidden.add(snapshot, person);
        }
        hidden
    }

    /// The row as this person sees it, `None` when it is left out for them.
    pub fn through<'a>(&'a self, entry: &'a Entry) -> Option<&'a Entry> {
        if self.rows.is_empty() {
            return Some(entry);
        }
        match self.rows.get(&(entry.row.model, entry.row.id)) {
            None => Some(entry),
            Some(shown) => shown.as_deref(),
        }
    }

    /// Whether the row is shown otherwise than it is kept, or not at all.
    pub fn covers(&self, model: ModelKind, id: Uuid) -> bool {
        self.rows.contains_key(&(model, id))
    }

    /// Whether `op` would write over what is hidden: its text edited, or the placeholder saved
    /// as if it were the text.
    pub fn unwritable(&self, op: &Op) -> bool {
        match op {
            Op::LoroUpdate { model, id, .. } => self.covers(*model, *id),
            Op::Update { model, id, fields } => {
                self.covers(*model, *id)
                    && fields
                        .values()
                        .any(|v| matches!(v.as_str(), Some(COMMENT | ISSUE | DOCUMENT | UPDATE)))
            }
            _ => false,
        }
    }

    fn add(&mut self, snapshot: &Snapshot, person: Uuid) {
        use ModelKind as K;
        let by = |model, field: &'static str, id| snapshot.matching(model, field, Key::Id(id));
        for (model, field) in [
            (K::Reaction, "user_id"),
            (K::Attachment, "creator_id"),
            (K::Notification, "actor_id"),
            (K::DocumentVersion, "author_id"),
            (K::IssueDescriptionVersion, "author_id"),
        ] {
            for entry in by(model, field, person) {
                self.leave_out(entry);
            }
        }
        for entry in by(K::Comment, "author_id", person) {
            self.change(entry, |f| {
                f.insert("body".into(), Value::Bytes(COMMENT_BODY.clone()));
            });
        }
        for entry in by(K::DocumentComment, "author_id", person) {
            self.change(entry, |f| {
                f.insert("body".into(), Value::Str(COMMENT.into()));
                f.insert("quote".into(), Value::Str(String::new()));
            });
        }
        for model in [K::ProjectUpdate, K::InitiativeUpdate] {
            for entry in by(model, "author_id", person) {
                self.change(entry, |f| {
                    f.insert("body".into(), Value::Str(UPDATE.into()));
                });
            }
        }
        for entry in by(K::IssueHistory, "actor_id", person) {
            self.hide_title_change(entry);
        }
        for issue in by(K::Issue, "creator_id", person) {
            self.change(issue, |f| {
                f.insert("title".into(), Value::Str(ISSUE.into()));
                f.insert("description".into(), Value::Bytes(EMPTY_BODY.clone()));
            });
            for entry in by(K::IssueDescriptionVersion, "issue_id", issue.row.id) {
                self.leave_out(entry);
            }
            for entry in by(K::IssueHistory, "issue_id", issue.row.id) {
                self.hide_title_change(entry);
            }
        }
        for document in by(K::Document, "creator_id", person) {
            self.change(document, |f| {
                f.insert("title".into(), Value::Str(DOCUMENT.into()));
                f.insert("content".into(), Value::Bytes(EMPTY_BODY.clone()));
            });
            for entry in by(K::DocumentVersion, "document_id", document.row.id) {
                self.leave_out(entry);
            }
            // Others' comments quote the text that is hidden.
            for entry in by(K::DocumentComment, "document_id", document.row.id) {
                self.change(entry, |f| {
                    f.insert("quote".into(), Value::Str(String::new()));
                });
            }
        }
    }

    fn leave_out(&mut self, entry: &Entry) {
        self.rows.insert((entry.row.model, entry.row.id), None);
    }

    /// Replace fields of a row, on top of what was already replaced.
    fn change(&mut self, entry: &Entry, with: impl FnOnce(&mut Fields)) {
        let kept = || Some(Entry::new(entry.row.clone()));
        let key = (entry.row.model, entry.row.id);
        if let Some(shown) = self.rows.entry(key).or_insert_with(kept) {
            // Nothing else holds a row made here.
            if let Some(shown) = Arc::get_mut(shown) {
                with(&mut shown.row.fields);
            }
        }
    }

    /// An old and a new title say what the title was.
    fn hide_title_change(&mut self, entry: &Entry) {
        if entry.row.str("field") == "title" {
            self.change(entry, |f| {
                f.insert("from_value".into(), Value::Null);
                f.insert("to_value".into(), Value::Null);
            });
        }
    }
}
