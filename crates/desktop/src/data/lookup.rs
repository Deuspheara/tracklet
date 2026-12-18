//! Lookup tables derived from the object pool (states, users, teams, labels, projects, cycles,
//! initiatives).
//! Owns: `*Info` structs and `Lookup` (`Lookup::build`). Entry point: `Lookup::build(core)`.
//! Not allowed: rendering or mutation.
use super::activity::Activity;
use super::avatars::{avatar_of, icon_of, publish_looks};
use super::display::DisplayOpts;
use super::facts::FactsIndex;
use super::project_plans::ProjectPlans;
use super::triage::TriageRule;
use crate::i18n;
use gpui::Hsla;
use model::*;
use std::collections::{HashMap, HashSet};
use sync_client::ClientCore;
use ui::parse_hex;
use uuid::Uuid;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct StateInfo {
    pub id: Uuid,
    pub team: Uuid,
    pub name: String,
    pub kind: i64,
    pub color: Hsla,
    pub position: String,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct UserInfo {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub is_agent: bool,
    /// The person's colour, and the character and face they wear (their choice, else the default).
    pub color: Hsla,
    pub character: &'static str,
    pub face: &'static str,
}
#[derive(Clone, Debug, Default)]
pub struct TeamInfo {
    pub id: Uuid,
    pub name: String,
    pub key: String,
    /// Empty: the team shows its initial.
    pub icon: String,
    pub color: Option<Hsla>,
    /// The team a sub-team stands under, and what it takes from it (`INHERIT_*`).
    pub parent: Option<Uuid>,
    pub inherits: i64,
}
#[derive(Clone, Debug)]
pub struct LabelInfo {
    pub id: Uuid,
    /// `None` = a workspace label.
    pub team: Option<Uuid>,
    pub name: String,
    pub color: Hsla,
}
#[derive(Clone, Debug)]
pub struct ProjectInfo {
    pub id: Uuid,
    pub name: String,
    pub color: Hsla,
    /// The symbol on its tile (its choice, else the default).
    pub icon: &'static str,
    pub state: i64,
    pub target: Option<i64>,
}
#[derive(Clone, Debug)]
pub struct InitiativeInfo {
    pub id: Uuid,
    pub name: String,
    pub color: Hsla,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct CycleInfo {
    pub id: Uuid,
    pub team: Uuid,
    pub number: i64,
    pub name: String,
    pub starts: i64,
    pub ends: i64,
    /// Put away: not listed or offered until restored.
    pub archived_at: Option<i64>,
}

#[derive(Default, Debug)]
pub struct Lookup {
    pub me: Uuid,
    /// Milestone names by id, and the milestone of each issue that has one.
    pub milestones: HashMap<Uuid, String>,
    pub milestone_of: HashMap<Uuid, Uuid>,
    /// The display options teams open with.
    pub team_displays: HashMap<Uuid, DisplayOpts>,
    /// What some filters need beyond the rows; filled while such a filter is in use.
    pub facts: FactsIndex,
    /// Teams' triage rules, and the waiting issues as `(team, snoozed until)`.
    pub triage_rules: HashMap<Uuid, TriageRule>,
    pub triage: HashMap<Uuid, (Uuid, Option<i64>)>,
    /// Update and status times by issue; unlike the rest, kept current between rebuilds.
    pub activity: Activity,
    pub states: HashMap<Uuid, StateInfo>,
    pub states_by_team: HashMap<Uuid, Vec<Uuid>>,
    pub users: HashMap<Uuid, UserInfo>,
    /// Users without a workspace membership: still named in history, offered in no picker.
    pub outside: HashSet<Uuid>,
    pub teams: Vec<TeamInfo>,
    pub labels: HashMap<Uuid, LabelInfo>,
    pub projects: Vec<ProjectInfo>,
    /// Live initiatives, by name.
    pub initiatives: Vec<InitiativeInfo>,
    pub project_plans: ProjectPlans,
    pub cycles: Vec<CycleInfo>,
    pub views: Vec<(Uuid, String, String)>,
    pub workspace_name: String,
    /// The actor of everything the GitHub integration does. No user row: it is in no picker.
    pub github: Uuid,
    /// The actor of what GitLab's connector does (ADR 0031).
    pub gitlab: Uuid,
    /// The actor of what the server does by itself (automatic closing).
    pub automation: Uuid,
}

impl Lookup {
    pub fn build(core: &ClientCore) -> Lookup {
        let me = core.user_id;
        let mut l = Lookup {
            me,
            github: github_actor_id(core.workspace_id),
            gitlab: connector_actor_id(core.workspace_id, "gitlab"),
            automation: automation_actor_id(core.workspace_id),
            activity: Activity::from_pool(&core.pool),
            project_plans: ProjectPlans::from_pool(&core.pool),
            ..Default::default()
        };
        for r in core.pool.all(ModelKind::Workspace) {
            l.workspace_name = r.str("name").to_string();
        }
        for r in core.pool.all(ModelKind::WorkflowState) {
            let team = r.id_field("team_id").unwrap_or_default();
            l.states.insert(
                r.id,
                StateInfo {
                    id: r.id,
                    team,
                    name: r.str("name").into(),
                    kind: r.int("kind"),
                    color: parse_hex(r.str("color")),
                    position: r.str("position").into(),
                },
            );
            l.states_by_team.entry(team).or_default().push(r.id);
        }
        let ranks: HashMap<Uuid, String> = l
            .states
            .iter()
            .map(|(k, v)| (*k, v.position.clone()))
            .collect();
        for v in l.states_by_team.values_mut() {
            v.sort_by(|a, b| ranks[a].cmp(&ranks[b]));
        }
        for r in core.pool.all(ModelKind::User) {
            let is_agent = r.int("kind") == USER_AGENT;
            let (character, face) = avatar_of(core, r.id, is_agent);
            l.users.insert(
                r.id,
                UserInfo {
                    id: r.id,
                    name: shown_name(r.str("name"), i18n::t(i18n::CHROME_DELETED_USER)),
                    email: r.str("email").into(),
                    is_agent,
                    color: parse_hex(r.str("color")),
                    character,
                    face,
                },
            );
        }
        publish_looks(&l.users);
        let members: HashSet<Uuid> = core
            .pool
            .all(ModelKind::Membership)
            .filter(|r| r.id_field("team_id").is_none())
            .filter_map(|r| r.id_field("user_id"))
            .collect();
        // Not knowing our own membership means the rows are not all here: hide nobody.
        if members.contains(&me) {
            let outside = l.users.keys().filter(|u| !members.contains(u));
            l.outside = outside.copied().collect();
        }
        l.teams = core
            .pool
            .all(ModelKind::Team)
            .map(|r| {
                let profile = core.pool.get(ModelKind::TeamProfile, team_profile_id(r.id));
                let parent = profile.and_then(|p| p.id_field("parent_id"));
                TeamInfo {
                    id: r.id,
                    name: r.str("name").into(),
                    key: r.str("key").into(),
                    icon: profile.map_or("", |p| p.str("icon")).into(),
                    color: profile
                        .map(|p| p.str("color"))
                        .filter(|c| !c.is_empty())
                        .map(parse_hex),
                    parent,
                    inherits: profile.map_or(0, |p| p.int("inherits")),
                }
            })
            .collect();
        l.teams.sort_by(|a, b| a.name.cmp(&b.name));
        for r in core.pool.all(ModelKind::Label) {
            l.labels.insert(
                r.id,
                LabelInfo {
                    id: r.id,
                    team: r.id_field("team_id"),
                    name: r.str("name").into(),
                    color: parse_hex(r.str("color")),
                },
            );
        }
        l.projects = core
            .pool
            .all(ModelKind::Project)
            .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
            .map(|r| ProjectInfo {
                id: r.id,
                name: r.str("name").into(),
                color: parse_hex(r.str("color")),
                icon: icon_of(core, r.id),
                state: r.int("state"),
                target: r.get("target_date").and_then(Value::as_int),
            })
            .collect();
        l.projects.sort_by(|a, b| a.name.cmp(&b.name));
        l.initiatives = core
            .pool
            .all(ModelKind::Initiative)
            .filter(|r| matches!(r.get("archived_at"), Some(Value::Null)))
            .map(|r| InitiativeInfo {
                id: r.id,
                name: r.str("name").into(),
                color: parse_hex(r.str("color")),
            })
            .collect();
        l.initiatives
            .sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        l.cycles = core
            .pool
            .all(ModelKind::Cycle)
            .map(|r| CycleInfo {
                archived_at: core
                    .pool
                    .get(ModelKind::CycleArchive, cycle_archive_id(r.id))
                    .map(|a| a.int("archived_at")),
                id: r.id,
                team: r.id_field("team_id").unwrap_or_default(),
                number: r.int("number"),
                name: r.str("name").into(),
                starts: r.int("starts_at"),
                ends: r.int("ends_at"),
            })
            .collect();
        l.cycles.sort_by_key(|c| (c.team, c.starts));
        l.milestone_of = core
            .pool
            .all(ModelKind::IssueMilestone)
            .filter_map(|r| Some((r.id_field("issue_id")?, r.id_field("milestone_id")?)))
            .collect();
        l.team_displays = core
            .pool
            .all(ModelKind::TeamDisplay)
            .filter_map(|r| {
                let display = serde_json::from_str(r.str("display")).ok()?;
                Some((r.id_field("team_id")?, display))
            })
            .collect();
        l.milestones = core
            .pool
            .all(ModelKind::Milestone)
            .map(|r| (r.id, r.str("name").to_string()))
            .collect();
        let on = |r: &Row, field: &str| r.get(field) == Some(&Value::Bool(true));
        l.triage_rules = core
            .pool
            .all(ModelKind::TeamTriage)
            .filter_map(|r| {
                let rule = TriageRule {
                    enabled: on(r, "enabled"),
                    require_priority: on(r, "require_priority"),
                };
                Some((r.id_field("team_id")?, rule))
            })
            .collect();
        l.triage = core
            .pool
            .all(ModelKind::IssueTriage)
            .filter_map(|r| {
                let until = r.get("snoozed_until").and_then(Value::as_int);
                Some((r.id_field("issue_id")?, (r.id_field("team_id")?, until)))
            })
            .collect();
        l.views = core
            .pool
            .all(ModelKind::View)
            .map(|r| (r.id, r.str("name").to_string(), r.str("filter").to_string()))
            .collect();
        l.views.sort_by(|a, b| a.1.cmp(&b.1));
        l
    }

    /// How a group of sub-issues names its parent (known while grouping by parent).
    pub fn parent_title(&self, issue: Uuid) -> String {
        self.facts
            .get()
            .and_then(|f| f.parent_titles.get(&issue).cloned())
            .unwrap_or_else(|| i18n::t(i18n::MAC_DATA_PARENT_ISSUE).into())
    }

    /// Whether an issue of `team` may carry `label` (workspace labels fit every team; an
    /// unknown label is left to the server).
    pub fn label_fits(&self, label: Uuid, team: Uuid) -> bool {
        self.labels
            .get(&label)
            .is_none_or(|l| l.team.is_none_or(|t| t == team))
    }
    /// Whether `cycle` belongs to `team` (an unknown cycle is left to the server).
    pub fn cycle_fits(&self, cycle: Uuid, team: Uuid) -> bool {
        self.cycles
            .iter()
            .find(|c| c.id == cycle)
            .is_none_or(|c| c.team == team)
    }
    /// The labels every team shares, by name (the ones projects take).
    pub fn workspace_labels(&self) -> Vec<&LabelInfo> {
        let mut v: Vec<&LabelInfo> = self.labels.values().filter(|l| l.team.is_none()).collect();
        v.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        v
    }
    /// The cycles lists and choices offer: those not archived.
    pub fn listed_cycles(&self) -> impl DoubleEndedIterator<Item = &CycleInfo> {
        self.cycles.iter().filter(|c| c.archived_at.is_none())
    }
    pub fn team(&self, id: Uuid) -> Option<&TeamInfo> {
        self.teams.iter().find(|t| t.id == id)
    }
    pub fn user_name(&self, id: Uuid) -> String {
        if id == self.github {
            return GITHUB_ACTOR_NAME.into();
        }
        if id == self.gitlab {
            return "GitLab".into();
        }
        if id == self.automation {
            return "Tracklet".into();
        }
        self.users
            .get(&id)
            .map(|u| u.name.clone())
            .unwrap_or_else(|| i18n::t(i18n::MAC_DATA_SOMEONE).into())
    }
    /// The people and agents a picker may offer.
    pub fn members(&self) -> impl Iterator<Item = &UserInfo> {
        let users = self.users.values();
        users.filter(|u| !self.outside.contains(&u.id))
    }
    /// ENG-12, or `ENG-…` until the server assigned the number.
    pub fn identifier(&self, issue: &Row) -> String {
        let key = issue
            .id_field("team_id")
            .and_then(|t| self.team(t))
            .map_or("?", |t| t.key.as_str());
        match issue.int("number") {
            0 => format!("{key}-…"),
            n => format!("{key}-{n}"),
        }
    }
    pub fn state_rank(&self) -> HashMap<Uuid, (i64, String)> {
        self.states
            .iter()
            .map(|(k, v)| (*k, (v.kind, v.position.clone())))
            .collect()
    }
    /// The workflow state new issues start in: the team's first "Todo", else its first state.
    pub fn default_state(&self, team: Uuid) -> Option<Uuid> {
        let ids = self.states_by_team.get(&team)?;
        ids.iter()
            .find(|s| self.states[s].kind == STATE_TODO)
            .or(ids.first())
            .copied()
    }
    #[allow(dead_code)]
    pub fn current_cycle(&self, team: Uuid, today: i64) -> Option<&CycleInfo> {
        self.cycles
            .iter()
            .find(|c| c.team == team && c.starts <= today && today <= c.ends)
    }
}

/// What the server renames an erased account to (`erase::DELETED_NAME`).
const DELETED_NAME: &str = "Deleted user";

/// `name` as the reader sees it: an erased account's is said in `deleted`, their language's words.
fn shown_name(name: &str, deleted: &str) -> String {
    if name == DELETED_NAME { deleted } else { name }.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_erased_account_is_renamed() {
        let french = i18n::CHROME_DELETED_USER.0[1];
        assert_eq!(shown_name("Deleted user", french), "Utilisateur supprimé");
        let english = i18n::CHROME_DELETED_USER.english();
        assert_eq!(shown_name("Deleted user", english), "Deleted user");
        for other in ["Ada", "deleted user", "Deleted user 2", ""] {
            assert_eq!(shown_name(other, french), other);
        }
    }

    #[test]
    fn team_labels_and_cycles_fit_only_their_team() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let (team_label, shared, cycle) =
            (Uuid::from_u128(3), Uuid::from_u128(4), Uuid::from_u128(5));
        let mut l = Lookup::default();
        for (id, team) in [(team_label, Some(a)), (shared, None)] {
            let info = LabelInfo {
                id,
                team,
                name: "l".into(),
                color: Hsla::default(),
            };
            l.labels.insert(id, info);
        }
        l.cycles.push(CycleInfo {
            id: cycle,
            team: a,
            number: 1,
            name: "c".into(),
            starts: 0,
            ends: 1,
            archived_at: None,
        });
        assert!(l.label_fits(team_label, a) && !l.label_fits(team_label, b));
        assert!(l.label_fits(shared, a) && l.label_fits(shared, b));
        assert!(l.cycle_fits(cycle, a) && !l.cycle_fits(cycle, b));
    }
}
