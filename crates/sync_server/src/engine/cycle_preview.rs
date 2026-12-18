//! A team's cycle rule, tried before it is saved: what the Mac's daily job would create and move
//! today. The server runs no cycle rule itself; it plans with the same code and writes nothing.
//! Owns: `Engine::preview_cycles`. Entry points: the web app's preview route.
use super::{Engine, EngineError};
use model::cycle_plan::{Cyc, Plan, Rule, TeamNode, inherit_rules, plan, unfinished};
use model::*;
use uuid::Uuid;

const DAY_MS: i64 = 86_400_000;

/// Whether an admin's Mac has what the job needs: the job runs for admins and owners only, on the
/// rows of their own teams, and a sub-team that inherits cycles takes its rule from its parent.
fn some_mac_runs_it(rows: &[Row], team: Uuid) -> bool {
    let of = |model| rows.iter().filter(move |r| r.model == model);
    let parent = of(ModelKind::TeamProfile)
        .filter(|p| p.id_field("team_id") == Some(team))
        .filter(|p| p.int("inherits") & INHERIT_CYCLES != 0)
        .find_map(|p| p.id_field("parent_id"));
    let member = |user: Option<Uuid>, team: Uuid| {
        of(ModelKind::Membership)
            .any(|m| m.id_field("user_id") == user && m.id_field("team_id") == Some(team))
    };
    of(ModelKind::Membership)
        .filter(|m| m.id_field("team_id").is_none() && m.int("role") >= ROLE_ADMIN)
        .map(|m| m.id_field("user_id"))
        .any(|user| member(user, team) && parent.is_none_or(|p| member(user, p)))
}

/// The plan for `team` alone, with `typed` in place of its saved rule.
fn team_plan(rows: &[Row], team: Uuid, typed: Rule, today: i64) -> Plan {
    let of = |model| rows.iter().filter(move |r| r.model == model);
    let mut rules: Vec<Rule> = of(ModelKind::CycleRule)
        .filter_map(Rule::read)
        .filter(|r| r.team != team)
        .collect();
    rules.push(typed);
    let teams = of(ModelKind::TeamProfile).filter_map(|p| {
        Some(TeamNode {
            id: p.id_field("team_id")?,
            parent: p.id_field("parent_id"),
            inherits: p.int("inherits"),
        })
    });
    inherit_rules(&mut rules, teams);
    rules.retain(|r| r.team == team);
    let cycles: Vec<Cyc> = of(ModelKind::Cycle)
        .filter_map(Cyc::read)
        .filter(|c| c.team == team)
        .collect();
    let states: std::collections::HashMap<Uuid, i64> = of(ModelKind::WorkflowState)
        .map(|s| (s.id, s.int("kind")))
        .collect();
    let ours: std::collections::HashSet<Uuid> = cycles.iter().map(|c| c.id).collect();
    let open: Vec<(Uuid, Uuid)> = of(ModelKind::Issue)
        .filter_map(|r| Some((r, r.id_field("cycle_id")?)))
        .filter(|(_, cycle)| ours.contains(cycle))
        .filter(|(r, _)| {
            let state = r.id_field("state_id").and_then(|s| states.get(&s));
            unfinished(r, state.copied())
        })
        .map(|(r, cycle)| (r.id, cycle))
        .collect();
    plan(today, &rules, &cycles, &open)
}

impl Engine {
    /// What the daily job would do to `team` today if `rule` were its saved rule, and the cycles
    /// it would have afterwards that the moves point at. `None` when no admin's Mac would run the
    /// job for this team. Writes nothing.
    pub async fn preview_cycles(
        &self,
        ws: Uuid,
        team: Uuid,
        rule: Rule,
    ) -> Result<Option<(Plan, Vec<Cyc>)>, EngineError> {
        let today = self.clock.now_ms().div_euclid(DAY_MS);
        let mut read = self.store.begin(ws).await?;
        let rows = read
            .of_kinds(&[
                ModelKind::CycleRule,
                ModelKind::TeamProfile,
                ModelKind::Membership,
                ModelKind::Cycle,
                ModelKind::WorkflowState,
                ModelKind::Issue,
            ])
            .await?;
        drop(read);
        if !some_mac_runs_it(&rows, team) {
            return Ok(None);
        }
        let due = team_plan(&rows, team, rule, today);
        let mut cycles: Vec<Cyc> = rows
            .iter()
            .filter(|r| r.model == ModelKind::Cycle)
            .filter_map(Cyc::read)
            .filter(|c| c.team == team)
            .collect();
        cycles.extend(due.new_cycles.iter().copied());
        Ok(Some((due, cycles)))
    }
}
