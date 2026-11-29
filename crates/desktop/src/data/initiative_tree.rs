//! How initiatives sit under one another: who is under whom, where one may be moved, and the
//! order a list shows a group in. Every walk stops on a row it has seen, since two devices
//! working offline can hold a loop for a moment before the server refuses one change.
//!
//! Owns: `initiative_family`, `initiative_ancestors`, `initiative_can_nest`,
//! `initiative_outline`.
//! Not allowed: rendering or mutation.
use super::InitiativeRow;
use model::MAX_INITIATIVE_DEPTH;
use uuid::Uuid;

/// The initiative and every one under it, nearest first.
pub fn initiative_family(rows: &[InitiativeRow], id: Uuid) -> Vec<Uuid> {
    let mut all = vec![id];
    let mut at = 0;
    while at < all.len() {
        for r in rows {
            if r.parent == Some(all[at]) && !all.contains(&r.id) {
                all.push(r.id);
            }
        }
        at += 1;
    }
    all
}

/// The initiatives above one, its parent first.
pub fn initiative_ancestors(rows: &[InitiativeRow], id: Uuid) -> Vec<Uuid> {
    let parent = |of: Uuid| rows.iter().find(|r| r.id == of).and_then(|r| r.parent);
    let mut up = vec![];
    let mut at = parent(id);
    while let Some(p) = at.filter(|p| *p != id && !up.contains(p)) {
        up.push(p);
        at = parent(p);
    }
    up
}

/// Levels of the family of `id`, itself included.
fn height(rows: &[InitiativeRow], id: Uuid) -> usize {
    let depth_in_family = |member: Uuid| {
        let up = initiative_ancestors(rows, member);
        up.iter().position(|a| *a == id).map_or(0, |i| i + 1)
    };
    let below = initiative_family(rows, id);
    1 + below.into_iter().map(depth_in_family).max().unwrap_or(0)
}

/// Whether `child` may be put under `parent`: no loop, and no deeper than the server allows.
pub fn initiative_can_nest(rows: &[InitiativeRow], child: Uuid, parent: Uuid) -> bool {
    !initiative_family(rows, child).contains(&parent)
        && 1 + initiative_ancestors(rows, parent).len() + height(rows, child)
            <= MAX_INITIATIVE_DEPTH
}

/// The rows of one group as an outline: each followed by those of the group under it, with
/// their depth. The order given is kept among siblings.
pub fn initiative_outline(group: Vec<InitiativeRow>) -> Vec<(usize, InitiativeRow)> {
    let inside = |id: Option<Uuid>| id.is_some_and(|p| group.iter().any(|r| r.id == p));
    let mut order: Vec<(usize, usize)> = vec![];
    let mut seen = vec![false; group.len()];
    // Tops first; whatever they do not reach is a loop and is listed at the top level.
    for tops_only in [true, false] {
        for i in 0..group.len() {
            if seen[i] || (tops_only && inside(group[i].parent)) {
                continue;
            }
            let mut stack = vec![(0, i)];
            while let Some((depth, n)) = stack.pop() {
                if std::mem::replace(&mut seen[n], true) {
                    continue;
                }
                order.push((depth, n));
                let children = (0..group.len())
                    .rev()
                    .filter(|c| group[*c].parent == Some(group[n].id));
                stack.extend(children.map(|c| (depth + 1, c)));
            }
        }
    }
    let mut rows: Vec<Option<InitiativeRow>> = group.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|(depth, n)| Some((depth, rows[n].take()?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: u128, parent: Option<u128>) -> InitiativeRow {
        InitiativeRow {
            id: Uuid::from_u128(n),
            name: n.to_string(),
            summary: String::new(),
            description: String::new(),
            status: 0,
            owner: None,
            target: None,
            color: Default::default(),
            color_hex: String::new(),
            deleted: false,
            parent: parent.map(Uuid::from_u128),
            priority: 0,
            labels: vec![],
        }
    }

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn a_group_reads_as_an_outline() {
        let rows = vec![
            row(1, Some(3)),
            row(2, None),
            row(3, None),
            row(4, Some(1)),
            row(5, Some(9)),
        ];
        let shown: Vec<(usize, String)> = initiative_outline(rows)
            .into_iter()
            .map(|(d, r)| (d, r.name))
            .collect();
        let want = [(0, "2"), (0, "3"), (1, "1"), (2, "4"), (0, "5")];
        assert_eq!(shown, want.map(|(d, n)| (d, n.to_string())));
    }

    #[test]
    fn a_loop_still_lists_every_row_once() {
        let rows = vec![row(1, Some(2)), row(2, Some(1))];
        assert_eq!(initiative_outline(rows.clone()).len(), 2);
        assert_eq!(initiative_family(&rows, id(1)).len(), 2);
        assert_eq!(initiative_ancestors(&rows, id(1)), [id(2)]);
    }

    #[test]
    fn nesting_refuses_loops_and_a_sixth_level() {
        let mut rows = vec![row(1, None)];
        rows.extend((2..=MAX_INITIATIVE_DEPTH as u128).map(|n| row(n, Some(n - 1))));
        rows.push(row(20, None));
        rows.push(row(21, Some(20)));
        let deepest = id(MAX_INITIATIVE_DEPTH as u128);
        assert!(!initiative_can_nest(&rows, id(1), deepest), "a loop");
        assert!(!initiative_can_nest(&rows, id(2), id(2)));
        assert!(!initiative_can_nest(&rows, id(20), deepest), "too deep");
        // Two levels fit under the third, not under the fourth.
        assert!(initiative_can_nest(&rows, id(20), id(3)));
        assert!(!initiative_can_nest(&rows, id(20), id(4)));
    }
}
