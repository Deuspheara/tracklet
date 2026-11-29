//! Which issues a board lays out. A team's board, view or cycle has that team's statuses as
//! columns; My issues, a project and a workspace view can hold several teams, whose statuses of
//! the same kind and name share one column.
//!
//! Owns: `BoardScope`, `board_scope`, `state_for`, `stands_for`.
//! Entry points: `board_scope` (rendering, keyboard, drops).
//! Depends on: `data::lookup`, the page showing.
use super::*;
use std::collections::{HashMap, HashSet};

/// The board on screen.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct BoardScope {
    /// The teams whose issues it holds, in workspace order; never empty.
    pub teams: Vec<Uuid>,
    /// Under which name its hidden and collapsed columns are remembered.
    pub key: String,
}

impl Tracklet {
    /// The board showing, if a board is showing.
    pub(crate) fn board_scope(&self) -> Option<BoardScope> {
        if !self.showing_board() {
            return None;
        }
        let one = |team: Uuid, key: String| {
            Some(BoardScope {
                teams: vec![team],
                key,
            })
        };
        let many = |key: String| {
            let teams = self.teams_on_board();
            (!teams.is_empty()).then_some(BoardScope { teams, key })
        };
        match self.view {
            View::Board(t) => one(t, t.to_string()),
            View::Saved(id) => {
                let own = self.sync.read(|c| {
                    c.pool
                        .get(ModelKind::View, id)
                        .and_then(|r| r.id_field("team_id"))
                });
                match own.filter(|t| self.lookup.team(*t).is_some()) {
                    Some(t) => one(t, t.to_string()),
                    None => many(format!("view:{id}")),
                }
            }
            View::Cycle(id) => {
                let team = self.lookup.cycles.iter().find(|c| c.id == id)?.team;
                // The same columns stay hidden from one cycle of a team to the next.
                one(team, format!("cycle:{team}"))
            }
            View::Project(id) => many(format!("project:{id}")),
            View::MyIssues => many("my-issues".into()),
            _ => None,
        }
    }

    /// The teams of the issues the page lists; the current team while it lists none.
    fn teams_on_board(&self) -> Vec<Uuid> {
        let held: HashSet<Uuid> = self.sync.read(|c| {
            self.query
                .ids()
                .iter()
                .filter_map(|id| c.pool.get(ModelKind::Issue, *id)?.id_field("team_id"))
                .collect()
        });
        let teams: Vec<Uuid> = self
            .lookup
            .teams
            .iter()
            .map(|t| t.id)
            .filter(|t| held.contains(t))
            .collect();
        if teams.is_empty() {
            return self.current_team().into_iter().collect();
        }
        teams
    }

    /// The status of `team` that a column headed by `state` stands for: that status itself, or
    /// the team's one of the same kind and name. `None` when the team has no such status.
    pub(super) fn state_for(&self, state: Uuid, team: Uuid) -> Option<Uuid> {
        let l = &self.lookup;
        let column = l.states.get(&state)?;
        if column.team == team {
            return Some(state);
        }
        l.states_by_team.get(&team)?.iter().copied().find(|s| {
            l.states.get(s).is_some_and(|x| {
                x.kind == column.kind && x.name.to_lowercase() == column.name.to_lowercase()
            })
        })
    }

    /// The status columns of `teams`: one team's workflow as it is; several teams' merged, in
    /// the order of their kinds.
    pub(super) fn status_columns(&self, teams: &[Uuid]) -> Vec<Uuid> {
        let l = &self.lookup;
        let mut seen = HashSet::new();
        let mut out: Vec<(i64, Uuid)> = teams
            .iter()
            .filter_map(|t| l.states_by_team.get(t))
            .flatten()
            .filter_map(|s| l.states.get(s))
            .filter(|s| teams.len() == 1 || seen.insert((s.kind, s.name.to_lowercase())))
            .map(|s| (s.kind, s.id))
            .collect();
        if teams.len() > 1 {
            out.sort_by_key(|s| s.0);
        }
        out.into_iter().map(|s| s.1).collect()
    }

    /// For each status of `teams`, the column of `columns` it is shown in.
    pub(super) fn stands_for(&self, teams: &[Uuid], columns: &[Uuid]) -> HashMap<Uuid, Uuid> {
        let l = &self.lookup;
        let named = |s: &Uuid| l.states.get(s).map(|x| (x.kind, x.name.to_lowercase()));
        let by_name: HashMap<_, Uuid> = columns
            .iter()
            .filter_map(|c| Some((named(c)?, *c)))
            .collect();
        teams
            .iter()
            .filter_map(|t| l.states_by_team.get(t))
            .flatten()
            .filter_map(|s| {
                let own = columns.contains(s).then_some(*s);
                Some((*s, own.or_else(|| by_name.get(&named(s)?).copied())?))
            })
            .collect()
    }
}
