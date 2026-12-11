//! Issue relations (blocks / blocked by / related / duplicate): add, remove, reverse display, blocked set.
//! Marking a duplicate also closes it, in the same change (one undo).
//!
//! Owns: `relation_view`, `plan_relation`, `Tracklet::add_relation`, `remove_relation`, `relations_of`,
//! `blocked_issue_ids`. A relation is one `IssueRelation` row; "blocked by" is the same row seen from the other end.
//! Entry points: `add_relation(issue, other, kind)`, `remove_relation(id)`.
//! Not allowed: rendering.
use crate::app::{RelKind, Tracklet};
use crate::data::{is_trashed, live_issue};
use crate::i18n;
use gpui::Context;
use model::Entity as _;
use model::*;
use protocol::Op;
use std::collections::HashSet;
use uuid::Uuid;
use web_time::Instant;

/// A stored relation row: `(row id, issue_id, related_issue_id, stored kind)`.
pub(crate) type RelRaw = (Uuid, Uuid, Uuid, i64);

/// Relations of `issue` as the user reads them (reverse side included): `(row id, kind, other issue)`.
pub(crate) fn relation_view(rows: &[RelRaw], issue: Uuid) -> Vec<(Uuid, RelKind, Uuid)> {
    let mut v: Vec<(Uuid, RelKind, Uuid)> = rows
        .iter()
        .filter_map(|&(id, a, b, k)| {
            let (kind, other) = match (a == issue, b == issue, k) {
                (true, _, 0) => (RelKind::Blocks, b),
                (_, true, 0) => (RelKind::BlockedBy, a),
                (true, _, 1) | (_, true, 1) => (RelKind::Related, if a == issue { b } else { a }),
                (true, _, 2) => (RelKind::Duplicate, b),
                (_, true, 2) => (RelKind::DuplicatedBy, a),
                _ => return None,
            };
            Some((id, kind, other))
        })
        .collect();
    let rank = |k: RelKind| RelKind::ALL.iter().position(|x| *x == k).unwrap_or(4);
    v.sort_by_key(|(_, k, _)| rank(*k));
    v
}

/// The `(issue_id, related_issue_id, stored kind)` to insert for "`issue` `kind` `other`",
/// or `None` when it is a self relation, a duplicate, or contradicts an existing one.
pub(crate) fn plan_relation(
    rows: &[RelRaw],
    issue: Uuid,
    other: Uuid,
    kind: RelKind,
) -> Option<(Uuid, Uuid, i64)> {
    if issue == other {
        return None;
    }
    let (a, b) = match kind {
        RelKind::BlockedBy => (other, issue),
        _ => (issue, other),
    };
    // One relation per pair: a second one (or the mirrored one) would contradict or repeat it.
    let clash = rows
        .iter()
        .any(|&(_, ra, rb, _)| (ra == a && rb == b) || (ra == b && rb == a));
    (!clash).then_some((a, b, kind.stored()))
}

impl Tracklet {
    pub(crate) fn relation_rows_for_move(&self, issue: Uuid) -> Vec<RelRaw> {
        self.relation_rows(issue)
    }

    fn relation_rows(&self, issue: Uuid) -> Vec<RelRaw> {
        self.sync.read(|c| {
            let mut v: Vec<RelRaw> = vec![];
            for field in ["issue_id", "related_issue_id"] {
                for r in c.pool.by_index(ModelKind::IssueRelation, field, issue) {
                    let t = (
                        r.id,
                        r.id_field("issue_id").unwrap_or_default(),
                        r.id_field("related_issue_id").unwrap_or_default(),
                        r.int("kind"),
                    );
                    if !v.iter().any(|x| x.0 == t.0) {
                        v.push(t);
                    }
                }
            }
            v
        })
    }

    /// Relations of `issue` as displayed: `(relation id, kind, other issue)`.
    pub(crate) fn relations_of(&self, issue: Uuid) -> Vec<(Uuid, RelKind, Uuid)> {
        let mut shown = relation_view(&self.relation_rows(issue), issue);
        self.sync
            .read(|c| shown.retain(|(_, _, other)| !is_trashed(&c.pool, *other)));
        shown
    }

    /// Say "`issue` `kind` `other`". Returns the new relation row id, or toasts why not.
    pub fn add_relation(
        &mut self,
        issue: Uuid,
        other: Uuid,
        kind: RelKind,
        cx: &mut Context<Self>,
    ) -> Option<Uuid> {
        let mut rows = self.relation_rows(issue);
        rows.extend(self.relation_rows(other));
        let Some((a, b, k)) = plan_relation(&rows, issue, other, kind) else {
            self.toasts.push((
                i18n::t(i18n::MAC_APP_THOSE_ISSUES_ARE_ALREADY_RELATED).into(),
                Instant::now(),
            ));
            cx.notify();
            return None;
        };
        let team = self.sync.read(|c| {
            c.pool
                .get(ModelKind::Issue, a)
                .and_then(|r| r.id_field("team_id"))
        })?;
        let id = self.sync.with_core(|c| c.new_id());
        let rel = IssueRelation {
            id,
            team_id: team,
            issue_id: a,
            related_issue_id: b,
            kind: k,
        };
        let mut ops = vec![Op::Insert {
            model: ModelKind::IssueRelation,
            id,
            fields: rel.to_fields(),
        }];
        if kind == RelKind::Duplicate && self.lookup.waiting(a) {
            ops.push(Op::Delete {
                model: ModelKind::IssueTriage,
                id: issue_triage_id(a),
            });
        }
        if kind == RelKind::Duplicate
            && let Some(state) = self.duplicate_state(a, team)
        {
            let mut fields = Fields::new();
            fields.insert("state_id".into(), Value::Id(state));
            ops.push(Op::Update {
                model: ModelKind::Issue,
                id: a,
                fields,
            });
        }
        self.mutate(ops, cx);
        if kind == RelKind::Duplicate {
            let said = format!(
                "{} marked as duplicate of {}",
                self.identifier_of(a),
                self.identifier_of(b)
            );
            self.toasts.push((said, Instant::now()));
        }
        Some(id)
    }

    /// The status `issue` takes when marked as a duplicate: its team's canceled status named
    /// "Duplicate", else the one it already has if that is canceled, else the first canceled one.
    /// `None` when nothing needs to change.
    fn duplicate_state(&self, issue: Uuid, team: Uuid) -> Option<Uuid> {
        let l = &self.lookup;
        let now = self
            .sync
            .read(|c| c.pool.get(ModelKind::Issue, issue)?.id_field("state_id"))?;
        let canceled: Vec<_> = l
            .states_by_team
            .get(&team)?
            .iter()
            .filter_map(|s| l.states.get(s))
            .filter(|s| s.kind == STATE_CANCELED)
            .collect();
        let to = canceled
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case("duplicate"))
            .or_else(|| canceled.iter().find(|s| s.id == now))
            .or_else(|| canceled.first())?
            .id;
        (to != now).then_some(to)
    }

    /// Delete one relation row (undoable).
    pub fn remove_relation(&mut self, id: Uuid, cx: &mut Context<Self>) {
        self.mutate(
            vec![Op::Delete {
                model: ModelKind::IssueRelation,
                id,
            }],
            cx,
        );
    }

    /// Issues that an unfinished issue blocks: they show the "blocked" badge.
    pub(crate) fn blocked_issue_ids(&self) -> HashSet<Uuid> {
        self.sync.read(|c| {
            c.pool
                .all(ModelKind::IssueRelation)
                .filter(|r| r.int("kind") == 0)
                .filter(|r| {
                    r.id_field("issue_id")
                        .and_then(|i| live_issue(&c.pool, i))
                        .and_then(|i| i.id_field("state_id"))
                        .and_then(|s| self.lookup.states.get(&s))
                        .is_some_and(|s| s.kind < 3)
                })
                .filter_map(|r| r.id_field("related_issue_id"))
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn view_reverses_blocks_for_the_other_end() {
        let rows = vec![(id(10), id(1), id(2), 0)];
        assert_eq!(
            relation_view(&rows, id(1)),
            vec![(id(10), RelKind::Blocks, id(2))]
        );
        assert_eq!(
            relation_view(&rows, id(2)),
            vec![(id(10), RelKind::BlockedBy, id(1))]
        );
        assert!(relation_view(&rows, id(3)).is_empty());
    }

    #[test]
    fn view_related_is_symmetric_and_duplicate_reverses() {
        let rows = vec![(id(10), id(1), id(2), 1), (id(11), id(1), id(3), 2)];
        assert_eq!(relation_view(&rows, id(2))[0].1, RelKind::Related);
        assert_eq!(relation_view(&rows, id(1))[0].1, RelKind::Related);
        assert_eq!(relation_view(&rows, id(3))[0].1, RelKind::DuplicatedBy);
        assert_eq!(relation_view(&rows, id(1))[1].1, RelKind::Duplicate);
    }

    #[test]
    fn plan_swaps_roles_for_blocked_by() {
        assert_eq!(
            plan_relation(&[], id(1), id(2), RelKind::BlockedBy),
            Some((id(2), id(1), 0))
        );
        assert_eq!(
            plan_relation(&[], id(1), id(2), RelKind::Blocks),
            Some((id(1), id(2), 0))
        );
    }

    #[test]
    fn plan_rejects_self_repeats_and_contradictions() {
        assert!(plan_relation(&[], id(1), id(1), RelKind::Related).is_none());
        let rows = vec![(id(10), id(1), id(2), 0)];
        // Same relation again, and the mirrored block, are refused.
        assert!(plan_relation(&rows, id(1), id(2), RelKind::Blocks).is_none());
        assert!(plan_relation(&rows, id(2), id(1), RelKind::Blocks).is_none());
        // Equivalent phrasing of the same block.
        assert!(plan_relation(&rows, id(2), id(1), RelKind::BlockedBy).is_none());
        // A symmetric relation next to a block is refused as well.
        assert!(plan_relation(&rows, id(1), id(2), RelKind::Related).is_none());
        let rel = vec![(id(11), id(1), id(2), 1)];
        assert!(plan_relation(&rel, id(2), id(1), RelKind::Related).is_none());
        assert!(plan_relation(&rel, id(1), id(3), RelKind::Related).is_some());
    }
}
