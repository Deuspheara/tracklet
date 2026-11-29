//! Cycle automation rules as pure planning code: create the next cycles and roll unfinished issues over.
//! Owns: `Rule`, `Cyc`, `Plan`, `plan`, `cycle_id`. No pool access, no rendering.
//! Idempotency: cycle ids are derived from `(team, number)` and a plan is computed from the current
//! state only, so applying it and planning again yields an empty plan; two clients planning the same
//! state produce identical rows.
use uuid::Uuid;

/// Per-team automation settings (mirrors the `CycleRule` entity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    pub team: Uuid,
    pub cadence_weeks: i64,
    /// Create the next cycles automatically (one current and one upcoming at all times).
    pub auto_start: bool,
    /// Days between the end of a cycle and the start of the next one.
    pub cooldown_days: i64,
    /// Move unfinished issues of ended cycles to the next cycle.
    pub rollover: bool,
}

/// Existing cycle (days since epoch, inclusive end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cyc {
    pub id: Uuid,
    pub team: Uuid,
    pub number: i64,
    pub starts: i64,
    pub ends: i64,
}

/// A cycle the plan creates.
pub(crate) type NewCycle = Cyc;

/// What to write: cycles first, then issue moves `(issue, to_cycle)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub new_cycles: Vec<NewCycle>,
    pub moves: Vec<(Uuid, Uuid)>,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.new_cycles.is_empty() && self.moves.is_empty()
    }
}

pub(crate) use model::cycle_id;

/// Maximum cycles created per run per team (guards against a corrupt calendar).
const MAX_NEW: usize = 6;

/// Plan the automation for `today` (days since epoch). `open` lists `(issue, cycle)` of live issues
/// that are neither done, canceled nor archived and sit in a cycle.
pub(crate) fn plan(today: i64, rules: &[Rule], cycles: &[Cyc], open: &[(Uuid, Uuid)]) -> Plan {
    let mut out = Plan::default();
    let mut all: Vec<Cyc> = cycles.to_vec();
    for rule in rules {
        let len = rule.cadence_weeks.clamp(1, 8) * 7;
        let gap = rule.cooldown_days.clamp(0, 28);
        let mut mine: Vec<Cyc> = all
            .iter()
            .filter(|c| c.team == rule.team)
            .copied()
            .collect();
        mine.sort_by_key(|c| (c.starts, c.number));
        if rule.auto_start {
            for _ in 0..MAX_NEW {
                let last = mine.last().copied();
                let need = match last {
                    None => true,
                    Some(l) => l.ends < today || !mine.iter().any(|c| c.starts > today),
                };
                if !need {
                    break;
                }
                let mut starts = last.map_or(today, |l| l.ends + 1 + gap);
                // A stale calendar restarts today instead of back-filling history.
                if starts + len - 1 < today {
                    starts = today;
                }
                let number = last.map_or(1, |l| l.number + 1);
                let c = Cyc {
                    id: cycle_id(rule.team, number),
                    team: rule.team,
                    number,
                    starts,
                    ends: starts + len - 1,
                };
                mine.push(c);
                out.new_cycles.push(c);
                all.push(c);
            }
        }
        if rule.rollover {
            for cy in mine.iter().filter(|c| c.ends < today) {
                let Some(target) = mine
                    .iter()
                    .filter(|n| n.ends >= today && n.starts > cy.ends)
                    .min_by_key(|n| n.starts)
                else {
                    continue;
                };
                for (issue, _) in open.iter().filter(|(_, c)| *c == cy.id) {
                    out.moves.push((*issue, target.id));
                }
            }
        }
    }
    out.moves.sort();
    out.moves.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(team: Uuid) -> Rule {
        Rule {
            team,
            cadence_weeks: 2,
            auto_start: true,
            cooldown_days: 0,
            rollover: true,
        }
    }
    fn cyc(team: Uuid, number: i64, starts: i64, ends: i64) -> Cyc {
        Cyc {
            id: cycle_id(team, number),
            team,
            number,
            starts,
            ends,
        }
    }
    /// Apply a plan to the in-memory state the way the app does.
    fn apply(p: &Plan, cycles: &mut Vec<Cyc>, open: &mut [(Uuid, Uuid)]) {
        cycles.extend(p.new_cycles.iter().copied());
        for (i, to) in &p.moves {
            if let Some(o) = open.iter_mut().find(|o| o.0 == *i) {
                o.1 = *to;
            }
        }
    }

    #[test]
    fn creates_current_and_next_from_nothing() {
        let t = Uuid::from_u128(1);
        let p = plan(100, &[rule(t)], &[], &[]);
        assert_eq!(p.new_cycles.len(), 2);
        assert_eq!((p.new_cycles[0].starts, p.new_cycles[0].ends), (100, 113));
        assert_eq!((p.new_cycles[1].starts, p.new_cycles[1].number), (114, 2));
    }

    #[test]
    fn rolls_unfinished_issues_into_the_next_cycle_and_is_idempotent() {
        let t = Uuid::from_u128(1);
        let mut cycles = vec![cyc(t, 1, 70, 83), cyc(t, 2, 84, 97)];
        let (a, b) = (Uuid::from_u128(10), Uuid::from_u128(11));
        let mut open = vec![(a, cycles[0].id), (b, cycles[1].id)];
        let today = 99;
        let p = plan(today, &[rule(t)], &cycles, &open);
        // cycle 3 current (98..111) and 4 upcoming; both ended cycles roll into cycle 3
        assert_eq!(
            p.new_cycles.iter().map(|c| c.number).collect::<Vec<_>>(),
            [3, 4]
        );
        let c3 = cycle_id(t, 3);
        assert_eq!(p.moves, {
            let mut m = vec![(a, c3), (b, c3)];
            m.sort();
            m
        });
        apply(&p, &mut cycles, &mut open);
        assert!(plan(today, &[rule(t)], &cycles, &open).is_empty());
        // two clients computing the same plan produce the same rows
        assert_eq!(
            p,
            plan(
                today,
                &[rule(t)],
                &[cyc(t, 1, 70, 83), cyc(t, 2, 84, 97)],
                &[(a, cycle_id(t, 1)), (b, cycle_id(t, 2))]
            )
        );
    }

    #[test]
    fn cooldown_leaves_a_gap_and_rollover_waits_for_a_target() {
        let t = Uuid::from_u128(2);
        let mut r = rule(t);
        r.cooldown_days = 3;
        let cycles = vec![cyc(t, 1, 70, 83)];
        let i = Uuid::from_u128(5);
        let open = vec![(i, cycles[0].id)];
        let p = plan(85, &[r], &cycles, &open);
        // today is inside the cooldown (84..86): next cycle starts at 87, nothing current
        assert_eq!(p.new_cycles[0].starts, 87);
        assert_eq!(p.moves, vec![(i, cycle_id(t, 2))]);
        // without auto_start and without a next cycle nothing can roll over
        r.auto_start = false;
        assert!(plan(85, &[r], &cycles, &open).is_empty());
    }

    #[test]
    fn stale_calendar_restarts_today_and_rules_are_per_team() {
        let (t1, t2) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let cycles = vec![cyc(t1, 1, 0, 13)];
        let mut off = rule(t2);
        off.auto_start = false;
        off.rollover = false;
        let p = plan(500, &[rule(t1), off], &cycles, &[]);
        assert!(p.new_cycles.iter().all(|c| c.team == t1));
        assert_eq!(p.new_cycles[0].starts, 500);
        assert_eq!(p.new_cycles[0].number, 2);
    }
}
