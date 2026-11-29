//! Search without SQLite's FTS5. Issues: every word of the query must start a word of the title or
//! the description; matches in the title rank first. Comments: every word must start a word of the
//! text; shorter comments rank first.
//!
//! Owns: `SearchIndex`. Not allowed: browser APIs (this file builds natively for its test).
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Default)]
pub struct SearchIndex {
    issues: HashMap<Uuid, (Vec<String>, Vec<String>)>,
    comments: HashMap<Uuid, Comment>,
}

struct Comment {
    issue: Uuid,
    text: String,
    words: Vec<String>,
}

/// Words a comment's snippet shows.
const SNIPPET_WORDS: usize = 12;

/// The words of `text` around the first one that starts with `query`, on one line.
fn snippet(text: &str, query: &str) -> String {
    let all: Vec<&str> = text.split_whitespace().collect();
    let hit = all
        .iter()
        .position(|w| words(w).iter().any(|w| w.starts_with(query)))
        .unwrap_or(0);
    // A little before the match, and as many words as there are room for at the end.
    let start = hit
        .saturating_sub(SNIPPET_WORDS / 3)
        .min(all.len().saturating_sub(SNIPPET_WORDS));
    let end = (start + SNIPPET_WORDS).min(all.len());
    let before = if start > 0 { "…" } else { "" };
    let after = if end < all.len() { "…" } else { "" };
    format!("{before}{}{after}", all[start..end].join(" "))
}

/// Lower-case words of `text`, with the common Latin accents removed.
fn words(text: &str) -> Vec<String> {
    let folded: String = text
        .chars()
        .flat_map(char::to_lowercase)
        .map(fold)
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

impl SearchIndex {
    pub fn put(&mut self, id: Uuid, title: &str, body: &str) {
        self.issues.insert(id, (words(title), words(body)));
    }

    pub fn put_comment(&mut self, id: Uuid, issue: Uuid, text: &str) {
        let comment = Comment {
            issue,
            words: words(text),
            text: text.to_string(),
        };
        self.comments.insert(id, comment);
    }

    /// Forget the issue or comment `id`.
    pub fn remove(&mut self, id: &Uuid) {
        self.issues.remove(id);
        self.comments.remove(id);
    }

    pub fn clear(&mut self) {
        self.issues.clear();
        self.comments.clear();
    }

    /// Comments matching `query`, best first: (issue, comment, the words around the match).
    pub fn search_comments(&self, query: &str, limit: usize) -> Vec<(Uuid, Uuid, String)> {
        let query = words(query);
        let Some(first) = query.first() else {
            return vec![];
        };
        let mut hits: Vec<(usize, Uuid, &Comment)> = self
            .comments
            .iter()
            .filter(|(_, c)| {
                query
                    .iter()
                    .all(|q| c.words.iter().any(|w| w.starts_with(q.as_str())))
            })
            .map(|(id, c)| (c.words.len(), *id, c))
            .collect();
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        hits.into_iter()
            .take(limit)
            .map(|(_, id, c)| (c.issue, id, snippet(&c.text, first)))
            .collect()
    }

    /// Issue ids matching `query`, best first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Uuid> {
        let query = words(query);
        if query.is_empty() {
            return vec![];
        }
        let mut hits: Vec<(usize, usize, Uuid)> = self
            .issues
            .iter()
            .filter_map(|(id, (title, body))| {
                let starts = |list: &[String], q: &str| list.iter().any(|w| w.starts_with(q));
                let mut outside_title = 0;
                for q in &query {
                    if !starts(title, q) {
                        if !starts(body, q) {
                            return None;
                        }
                        outside_title += 1;
                    }
                }
                Some((outside_title, title.len(), *id))
            })
            .collect();
        // Ids are time-ordered: among equals the newest issue comes first.
        hits.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(b.2.cmp(&a.2)));
        hits.into_iter().take(limit).map(|h| h.2).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_word_prefixes_and_ranks_titles_first() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut index = SearchIndex::default();
        index.put(a, "Fix login redirect", "");
        index.put(b, "Écrire la doc", "the login page");
        assert_eq!(index.search("fix log", 10), vec![a]);
        assert_eq!(index.search("login", 10), vec![a, b]);
        assert_eq!(index.search("ecri", 10), vec![b]);
        index.remove(&a);
        assert!(index.search("fix", 10).is_empty());
    }

    #[test]
    fn comments_are_searched_by_their_words_and_forgotten_when_deleted() {
        let (issue, id) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut index = SearchIndex::default();
        index.put_comment(
            id,
            issue,
            "The outbox is replayed before the handshake completes,\nevery time we reconnect to it, again and again",
        );
        let hits = index.search_comments("handsh outbox", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].0, hits[0].1), (issue, id));
        assert!(hits[0].2.contains("handshake"), "{}", hits[0].2);
        assert!(!hits[0].2.contains('\n') && hits[0].2.ends_with('…'));
        assert!(index.search("handshake", 10).is_empty());
        index.remove(&id);
        assert!(index.search_comments("handshake", 10).is_empty());
    }
}
