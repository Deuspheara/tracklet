//! Search query parsing: `assignee:` / `status:` / `label:` / `priority:` operators and ID jumps.
//! Owns: `Parsed`, `parse_query`, `id_query`, `op_matches`.
//! Pure functions, covered by `tests.rs`.
use super::*;

/// Cap on rendered hits.
pub(super) const MAX_HITS: usize = 60;

/// A parsed query: free text for FTS plus operator filters.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct Parsed {
    pub text: String,
    pub assignee: Option<String>,
    pub status: Option<String>,
    pub label: Option<String>,
    pub priority: Option<String>,
}

/// Split a raw query into operators and free text.
pub(crate) fn parse_query(q: &str) -> Parsed {
    let mut p = Parsed::default();
    let mut text = vec![];
    for w in q.split_whitespace() {
        match w.split_once(':') {
            Some((k, v)) if !v.is_empty() => match k.to_lowercase().as_str() {
                "assignee" => p.assignee = Some(v.to_lowercase()),
                "status" => p.status = Some(v.to_lowercase()),
                "label" => p.label = Some(v.to_lowercase()),
                "priority" => p.priority = Some(v.to_lowercase()),
                _ => text.push(w),
            },
            _ => text.push(w),
        }
    }
    p.text = text.join(" ");
    p
}

impl Parsed {
    /// True when the query uses any operator.
    pub(super) fn has_ops(&self) -> bool {
        self.assignee.is_some()
            || self.status.is_some()
            || self.label.is_some()
            || self.priority.is_some()
    }
}

/// `HBR-12`, `hbr12`, `12` -> (optional team key, number).
pub(super) fn id_query(text: &str) -> Option<(Option<String>, i64)> {
    let t = text.trim();
    if t.is_empty() || t.contains(' ') {
        return None;
    }
    let digits_at = t.find(|c: char| c.is_ascii_digit())?;
    let (key, num) = t.split_at(digits_at);
    let key = key.trim_end_matches('-');
    let n: i64 = num.parse().ok()?;
    if key.is_empty() {
        Some((None, n))
    } else if key.chars().all(|c| c.is_ascii_alphabetic()) {
        Some((Some(key.to_uppercase()), n))
    } else {
        None
    }
}

/// True when a row satisfies every operator of the query.
pub(super) fn op_matches(p: &Parsed, r: &Row, l: &Lookup, me: Uuid) -> bool {
    if let Some(a) = &p.assignee {
        let who = r.id_field("assignee_id");
        let ok = match a.as_str() {
            "me" => who == Some(me),
            "none" | "unassigned" => who.is_none(),
            n => who
                .and_then(|u| l.users.get(&u))
                .is_some_and(|u| u.name.to_lowercase().contains(n)),
        };
        if !ok {
            return false;
        }
    }
    if let Some(s) = &p.status {
        let ok = r
            .id_field("state_id")
            .and_then(|id| l.states.get(&id))
            .is_some_and(|st| {
                st.name
                    .to_lowercase()
                    .replace(' ', "")
                    .contains(&s.replace('-', ""))
                    || kind_name(st.kind).to_lowercase() == *s
            });
        if !ok {
            return false;
        }
    }
    if let Some(lb) = &p.label {
        let ok = r
            .ids("label_ids")
            .iter()
            .filter_map(|x| l.labels.get(x))
            .any(|x| x.name.to_lowercase().contains(lb));
        if !ok {
            return false;
        }
    }
    if let Some(pr) = &p.priority
        && !priority_name(r.int("priority")).to_lowercase().contains(pr)
    {
        return false;
    }
    true
}
