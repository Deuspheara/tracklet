//! The headings a list can be grouped under: which one an issue belongs to, how it is named and
//! where it stands. The screen works out the same keys (`features/issues/groups.ts`).
//! Owns: `Heading`, `Grouper`.
use super::display::Grouping;
use super::filter::Facts;
use super::present::identifier;
use super::query::Rank;
use crate::web::workspace::Workspace;
use model::*;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct Heading {
    pub rank: Rank,
    pub name: String,
    /// What an issue under it has: an id or a priority; absent for "none" and for statuses.
    pub value: Option<String>,
    /// For a status heading: the kind and colour, and the status of this issue.
    pub status: Option<(i64, String, Uuid)>,
}

pub struct Grouper<'a> {
    ws: &'a Workspace,
    facts: &'a Facts,
    /// Where a status name stands among those of its kind: the earliest of any team.
    positions: HashMap<(i64, String), String>,
}

/// Started work first, then what is next, then the rest.
fn kind_order(kind: i64) -> i64 {
    match kind {
        STATE_STARTED => 0,
        STATE_TODO => 1,
        STATE_BACKLOG => 2,
        STATE_DONE => 3,
        _ => 4,
    }
}

impl<'a> Grouper<'a> {
    pub fn new(ws: &'a Workspace, facts: &'a Facts) -> Grouper<'a> {
        let mut positions: HashMap<(i64, String), String> = HashMap::new();
        for state in ws.rows(ModelKind::WorkflowState) {
            let at = state.str("position").to_string();
            positions
                .entry((state.int("kind"), state.str("name").to_string()))
                .and_modify(|first| {
                    if at < *first {
                        first.clone_from(&at);
                    }
                })
                .or_insert(at);
        }
        Grouper {
            ws,
            facts,
            positions,
        }
    }

    /// The heading of `issue`; none when the list is not grouped that way.
    pub fn heading(&self, by: Grouping, issue: &Row) -> Option<Heading> {
        let id = |field: &str| issue.id_field(field);
        Some(match by {
            Grouping::None => return None,
            Grouping::Status => {
                let state = self.ws.row(ModelKind::WorkflowState, id("state_id")?)?;
                self.status(state)
            }
            Grouping::Priority => self.priority(issue.int("priority")),
            Grouping::Assignee => self.named("assignee", id("assignee_id"), |id| {
                self.name_of(ModelKind::User, id)
            }),
            Grouping::Project => self.named("project", id("project_id"), |id| {
                self.name_of(ModelKind::Project, id)
            }),
            Grouping::Label => self.named("label", issue.ids("label_ids").first().copied(), |id| {
                self.name_of(ModelKind::Label, id)
            }),
            Grouping::Team => self.named("team", id("team_id"), |id| {
                self.name_of(ModelKind::Team, id)
            }),
            Grouping::Milestone => self.named(
                "milestone",
                self.facts.milestone.get(&issue.id).copied(),
                |id| self.name_of(ModelKind::Milestone, id),
            ),
            Grouping::Parent => self.named("parent", id("parent_id"), |parent| {
                self.ws
                    .row(ModelKind::Issue, parent)
                    .map(|p| format!("{} {}", identifier(self.ws, p), p.str("title")))
            }),
            Grouping::Cycle => {
                let cycle = id("cycle_id");
                let mut heading =
                    self.named("cycle", cycle, |id| self.name_of(ModelKind::Cycle, id));
                // The latest cycle first, whatever it is called.
                if let Some(row) = cycle.and_then(|id| self.ws.row(ModelKind::Cycle, id)) {
                    heading.rank.text = format!("{:020}", i64::MAX - row.int("number"));
                }
                heading
            }
        })
    }

    /// The headings shown even when nothing is under them.
    pub fn every(&self, by: Grouping, team: Option<Uuid>) -> Vec<Heading> {
        match by {
            Grouping::Priority => (0..=4).map(|p| self.priority(p)).collect(),
            Grouping::Status => self
                .ws
                .rows(ModelKind::WorkflowState)
                .filter(|s| team.is_none_or(|t| s.id_field("team_id") == Some(t)))
                .map(|s| self.status(s))
                .collect(),
            _ => vec![],
        }
    }

    fn status(&self, state: &Row) -> Heading {
        let (kind, name) = (state.int("kind"), state.str("name").to_string());
        let key = format!("status:{kind}:{name}");
        let position = self.positions.get(&(kind, name.clone()));
        Heading {
            rank: Rank {
                order: kind_order(kind),
                text: position.cloned().unwrap_or_default(),
                key,
            },
            name,
            value: None,
            status: Some((kind, state.str("color").to_string(), state.id)),
        }
    }

    fn priority(&self, priority: i64) -> Heading {
        let name = match priority {
            1 => "Urgent",
            2 => "High",
            3 => "Medium",
            4 => "Low",
            _ => "No priority",
        };
        Heading {
            rank: Rank {
                order: if priority == 0 { 9 } else { priority },
                text: String::new(),
                key: format!("priority:{priority}"),
            },
            name: name.to_string(),
            value: Some(priority.to_string()),
            status: None,
        }
    }

    /// A heading for the issues pointing at one row, or at none (which comes last).
    fn named(
        &self,
        prefix: &str,
        id: Option<Uuid>,
        name: impl Fn(Uuid) -> Option<String>,
    ) -> Heading {
        let value = id.map(|id| id.to_string());
        let name = match id {
            Some(id) => name(id).unwrap_or_else(|| "Unknown".into()),
            None => format!("No {prefix}"),
        };
        Heading {
            rank: Rank {
                order: i64::from(id.is_none()),
                text: if id.is_some() {
                    name.to_lowercase()
                } else {
                    String::new()
                },
                key: format!("{prefix}:{}", value.as_deref().unwrap_or("none")),
            },
            name,
            value,
            status: None,
        }
    }

    fn name_of(&self, model: ModelKind, id: Uuid) -> Option<String> {
        self.ws.row(model, id).map(|r| r.str("name").to_string())
    }
}
