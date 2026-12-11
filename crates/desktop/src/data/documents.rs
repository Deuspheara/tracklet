//! Documents as the screens read them.
//! Owns: `DocRow`, `DocThread`, `DocVersionRow`, `documents_in`, `document_threads`,
//! `document_versions`, `find_quote`.
//! Not allowed: rendering or mutation.
use crate::i18n;
use model::*;
use sync_client::Pool;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct DocRow {
    pub id: Uuid,
    pub title: String,
    pub team: Option<Uuid>,
    pub project: Option<Uuid>,
    pub issue: Option<Uuid>,
    pub creator: Uuid,
    pub created_at: i64,
    pub template: bool,
}

impl DocRow {
    pub fn read(r: &Row) -> DocRow {
        DocRow {
            id: r.id,
            title: match r.str("title").trim() {
                "" => i18n::t(i18n::MAC_DATA_UNTITLED).into(),
                t => t.to_string(),
            },
            team: r.id_field("team_id"),
            project: r.id_field("project_id"),
            issue: r.id_field("issue_id"),
            creator: r.id_field("creator_id").unwrap_or_default(),
            created_at: r.int("created_at"),
            template: r.get("is_template") == Some(&Value::Bool(true)),
        }
    }
}

/// Live documents that `keep` accepts, by title.
pub fn documents_in(pool: &Pool, keep: impl Fn(&DocRow) -> bool) -> Vec<DocRow> {
    let mut out: Vec<DocRow> = pool
        .all(ModelKind::Document)
        .filter(|r| r.get("archived_at").is_none_or(Value::is_null))
        .map(DocRow::read)
        .filter(|d| keep(d))
        .collect();
    out.sort_by_key(|d| (d.title.to_lowercase(), d.id));
    out
}

/// A comment on a passage and its replies, oldest first.
#[derive(Clone, Debug)]
pub struct DocThread {
    pub root: DocumentComment,
    pub replies: Vec<DocumentComment>,
}

pub fn document_threads(pool: &Pool, document: Uuid) -> Vec<DocThread> {
    let mut all: Vec<DocumentComment> = pool
        .by_index(ModelKind::DocumentComment, "document_id", document)
        .filter_map(|r| r.to_entity::<DocumentComment>())
        .collect();
    all.sort_by_key(|c| (c.created_at, c.id));
    let mut threads: Vec<DocThread> = all
        .iter()
        .filter(|c| c.parent_id.is_none())
        .map(|root| DocThread {
            root: root.clone(),
            replies: vec![],
        })
        .collect();
    for c in all {
        let Some(parent) = c.parent_id else { continue };
        if let Some(t) = threads.iter_mut().find(|t| t.root.id == parent) {
            t.replies.push(c);
        }
    }
    threads
}

#[derive(Clone, Debug)]
pub struct DocVersionRow {
    pub id: Uuid,
    pub title: String,
    pub author: Uuid,
    pub at: i64,
    pub content: Vec<u8>,
}

/// The kept versions of a document, newest first.
pub fn document_versions(pool: &Pool, document: Uuid) -> Vec<DocVersionRow> {
    let mut out: Vec<DocVersionRow> = pool
        .by_index(ModelKind::DocumentVersion, "document_id", document)
        .map(|r| DocVersionRow {
            id: r.id,
            title: r.str("title").to_string(),
            author: r.id_field("author_id").unwrap_or_default(),
            at: r.int("created_at"),
            content: match r.get("content") {
                Some(Value::Bytes(b)) => b.clone(),
                _ => vec![],
            },
        })
        .collect();
    out.sort_by_key(|v| (std::cmp::Reverse(v.at), v.id));
    out
}

/// Where `quote` is in `text` now: the occurrence nearest to character `offset`, as a byte
/// range. `None` once the passage is gone.
pub fn find_quote(text: &str, quote: &str, offset: i64) -> Option<std::ops::Range<usize>> {
    if quote.is_empty() {
        return None;
    }
    let was = text
        .char_indices()
        .nth(offset.max(0) as usize)
        .map_or(text.len(), |(i, _)| i);
    text.match_indices(quote)
        .min_by_key(|(at, _)| at.abs_diff(was))
        .map(|(at, found)| at..at + found.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_is_found_nearest_to_where_it_was() {
        let text = "é plan one, plan two";
        assert_eq!(find_quote(text, "plan", 0), Some(3..7));
        assert_eq!(find_quote(text, "plan", 12), Some(13..17));
        assert_eq!(find_quote(text, "gone", 0), None);
        assert_eq!(find_quote(text, "", 0), None);
    }
}
