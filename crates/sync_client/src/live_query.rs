//! Incrementally maintained, sorted query results. Updated from pool change events,
//! never recomputed from scratch after the first fill.
use crate::pool::{Change, Pool};
use model::*;
use std::cmp::Ordering;
use uuid::Uuid;

type RowCmp = Box<dyn Fn(&Row, &Row) -> Ordering + Send>;

pub struct LiveQuery {
    model: ModelKind,
    filter: Box<dyn Fn(&Row) -> bool + Send>,
    cmp: RowCmp,
    ids: Vec<Uuid>,
    pub version: u64,
}

impl LiveQuery {
    pub fn new(
        model: ModelKind,
        filter: impl Fn(&Row) -> bool + Send + 'static,
        cmp: impl Fn(&Row, &Row) -> Ordering + Send + 'static,
    ) -> Self {
        LiveQuery {
            model,
            filter: Box::new(filter),
            cmp: Box::new(cmp),
            ids: vec![],
            version: 0,
        }
    }

    pub fn fill(&mut self, pool: &Pool) {
        let mut rows: Vec<&Row> = pool.all(self.model).filter(|r| (self.filter)(r)).collect();
        rows.sort_by(|a, b| (self.cmp)(a, b).then(a.id.cmp(&b.id)));
        self.ids = rows.into_iter().map(|r| r.id).collect();
        self.version += 1;
    }

    pub fn ids(&self) -> &[Uuid] {
        &self.ids
    }
    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    fn position(&self, pool: &Pool, row: &Row) -> Result<usize, usize> {
        self.ids
            .binary_search_by(|id| match pool.get(self.model, *id) {
                Some(r) => (self.cmp)(r, row).then(r.id.cmp(&row.id)),
                None => Ordering::Less,
            })
    }

    /// Apply a batch of changes; returns whether the result set changed.
    pub fn apply(&mut self, pool: &Pool, changes: &[Change]) -> bool {
        let mut touched: Vec<Uuid> = changes
            .iter()
            .filter(|c| c.model == self.model)
            .map(|c| c.id)
            .collect();
        if touched.is_empty() {
            return false;
        }
        touched.sort_unstable();
        touched.dedup();
        let hit = |id: &Uuid| touched.binary_search(id).is_ok();
        // All of them leave before any returns: rows are found by comparing with the ones that
        // stay, whose order is still right even when several sort keys changed at once.
        let mut before = vec![];
        let mut at = 0;
        self.ids.retain(|id| {
            let leaves = hit(id);
            if leaves {
                before.push((at, *id));
            }
            at += 1;
            !leaves
        });
        for id in &touched {
            let now = pool.get(self.model, *id).filter(|r| (self.filter)(r));
            let Some(r) = now else { continue };
            if let Err(at) = self.position(pool, r) {
                self.ids.insert(at, *id);
            }
        }
        // An edit that keeps every row in place does not change the result set's shape.
        let after = self.ids.iter().enumerate().filter(|(_, id)| hit(id));
        let dirty = !after.map(|(at, id)| (at, *id)).eq(before);
        if dirty {
            self.version += 1;
        }
        dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pool::ChangeKind;

    fn row(id: u128, rank: i64) -> Row {
        let mut f = Fields::new();
        f.insert("priority".into(), Value::Int(rank));
        Row::new(ModelKind::Issue, Uuid::from_u128(id), f)
    }

    #[test]
    fn rows_whose_keys_change_together_end_up_in_order() {
        let mut pool = Pool::new();
        for (id, rank) in [(1, 10), (2, 20), (3, 30), (4, 40)] {
            pool.set(row(id, rank));
        }
        let mut q = LiveQuery::new(
            ModelKind::Issue,
            |r| r.int("priority") >= 0,
            |a, b| a.int("priority").cmp(&b.int("priority")),
        );
        q.fill(&pool);
        pool.take_changes();
        // The first two swap ends, the third leaves.
        for (id, rank) in [(1, 50), (2, 45), (3, -1)] {
            pool.set(row(id, rank));
        }
        let changes = pool.take_changes();
        assert!(q.apply(&pool, &changes));
        let order: Vec<u128> = q.ids().iter().map(|i| i.as_u128()).collect();
        assert_eq!(order, [4, 2, 1]);
        let same = [Change {
            model: ModelKind::Issue,
            id: Uuid::from_u128(2),
            kind: ChangeKind::Updated,
        }];
        assert!(!q.apply(&pool, &same), "nothing moved");
    }
}
