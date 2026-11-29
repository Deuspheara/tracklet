//! Derived cycle rows and rollover candidates.
//! Owns: `cycle_rows`, `cycle_team_key`, `cycle_incomplete`, `rollover_target`.
//! Depends on: `state::CRow`, `crate::data`.
use super::*;

impl Tracklet {
    /// Cycle summaries with progress, sorted for display.
    pub(crate) fn cycle_rows(&self) -> Vec<CRow> {
        let td = today();
        self.lookup
            .listed_cycles()
            .map(|cy| {
                let issues: Vec<Uuid> = self.sync.read(|c| {
                    c.pool
                        .by_index(ModelKind::Issue, "cycle_id", cy.id)
                        .map(|r| r.id)
                        .collect()
                });
                let (done, started, total) = self.scope_of(issues.clone().into_iter());
                CRow {
                    id: cy.id,
                    team: cy.team,
                    name: cy.name.clone(),
                    starts: cy.starts,
                    ends: cy.ends,
                    done,
                    started,
                    total,
                    status: if cy.starts <= td && td <= cy.ends {
                        CycleStatus::Current
                    } else if cy.starts > td {
                        CycleStatus::Upcoming
                    } else {
                        CycleStatus::Past
                    },
                    issues,
                }
            })
            .collect()
    }

    /// Team key prefix for cycle names.
    pub(super) fn cycle_team_key(&self, team: Uuid) -> String {
        self.lookup
            .team(team)
            .map_or(String::new(), |t| t.key.clone())
    }

    /// Issues of the cycle that are neither done, canceled nor archived.
    pub(crate) fn cycle_incomplete(&self, cid: Uuid) -> Vec<Uuid> {
        let l = &self.lookup;
        self.sync.read(|c| {
            c.pool
                .by_index(ModelKind::Issue, "cycle_id", cid)
                .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
                .filter(|r| {
                    r.id_field("state_id")
                        .and_then(|s| l.states.get(&s))
                        .is_none_or(|s| s.kind < STATE_DONE)
                })
                .map(|r| r.id)
                .collect()
        })
    }

    /// (target cycle if one follows, name, dates) the rollover would use.
    pub(super) fn rollover_target(&self, from: Uuid) -> Option<(Option<Uuid>, String, i64, i64)> {
        let l = &self.lookup;
        let cy = l.cycles.iter().find(|c| c.id == from)?;
        match l
            .cycles
            .iter()
            .filter(|c| c.team == cy.team && c.starts > cy.ends)
            .min_by_key(|c| c.starts)
        {
            Some(n) => Some((Some(n.id), n.name.clone(), n.starts, n.ends)),
            None => {
                let len = cy.ends - cy.starts;
                Some((
                    None,
                    format!("Cycle {}", cy.number + 1),
                    cy.ends + 1,
                    cy.ends + 1 + len,
                ))
            }
        }
    }
}
