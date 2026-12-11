//! List display options (grouping, ordering, visible properties) and the flat list `Item` rows.
//! Owns: `Grouping`, `OrderBy`, `Completed`, `Props`, `DisplayOpts`, `GroupKey`, `order_cmp`, `Item`,
//! and how a saved view stores its display options next to its filter.
//! Entry points: `GroupKey::of`, `order_cmp`, `view_json`, `view_display`.
use super::activity::Activity;
use super::filter_set::Filter;
use super::lookup::Lookup;
use crate::i18n;
use model::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Grouping {
    Status,
    Assignee,
    Project,
    Priority,
    Cycle,
    Label,
    None,
    Parent,
    Team,
    Milestone,
}

impl Grouping {
    /// Whether a board can draw one column per value of this grouping.
    pub fn makes_columns(self) -> bool {
        matches!(
            self,
            Self::Status | Self::Assignee | Self::Priority | Self::Project
        )
    }

    pub const ALL: [Grouping; 10] = [
        Grouping::Status,
        Grouping::Assignee,
        Grouping::Project,
        Grouping::Priority,
        Grouping::Cycle,
        Grouping::Label,
        Grouping::Parent,
        Grouping::Team,
        Grouping::Milestone,
        Grouping::None,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Grouping::Status => i18n::t(i18n::MAC_LISTS_STATUS),
            Grouping::Assignee => i18n::t(i18n::MAC_LISTS_ASSIGNEE),
            Grouping::Project => i18n::t(i18n::MAC_LISTS_PROJECT),
            Grouping::Priority => i18n::t(i18n::MAC_LISTS_PRIORITY),
            Grouping::Cycle => i18n::t(i18n::MAC_LISTS_CYCLE),
            Grouping::Label => i18n::t(i18n::MAC_LISTS_LABEL),
            Grouping::None => i18n::t(i18n::MAC_LISTS_NO_GROUPING),
            Grouping::Parent => i18n::t(i18n::MAC_LISTS_PARENT_ISSUE),
            Grouping::Team => i18n::t(i18n::MAC_LISTS_TEAM),
            Grouping::Milestone => i18n::t(i18n::MAC_LISTS_MILESTONE),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum OrderBy {
    Priority,
    Updated,
    Created,
    Due,
    Title,
    Manual,
    /// Longest in its current status first.
    TimeInStatus,
}

impl OrderBy {
    /// The orders offered.
    pub const ALL: [OrderBy; 7] = [
        OrderBy::Priority,
        OrderBy::Updated,
        OrderBy::TimeInStatus,
        OrderBy::Created,
        OrderBy::Due,
        OrderBy::Title,
        OrderBy::Manual,
    ];
    pub fn name(self) -> &'static str {
        match self {
            OrderBy::Priority => i18n::t(i18n::MAC_LISTS_PRIORITY),
            OrderBy::Updated => i18n::t(i18n::MAC_LISTS_UPDATED),
            OrderBy::Created => i18n::t(i18n::MAC_LISTS_CREATED2),
            OrderBy::Due => i18n::t(i18n::MAC_LISTS_DUE_DATE),
            OrderBy::Title => i18n::t(i18n::MAC_LISTS_TITLE),
            OrderBy::Manual => i18n::t(i18n::MAC_LISTS_MANUAL),
            OrderBy::TimeInStatus => i18n::t(i18n::MAC_LISTS_TIME_IN_STATUS),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Completed {
    All,
    Week,
    Month,
    None,
}

impl Completed {
    pub const ALL: [Completed; 4] = [
        Completed::All,
        Completed::Week,
        Completed::Month,
        Completed::None,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Completed::All => i18n::t(i18n::MAC_LISTS_ALL),
            Completed::Week => i18n::t(i18n::MAC_LISTS_PAST_WEEK),
            Completed::Month => i18n::t(i18n::MAC_LISTS_PAST_MONTH),
            Completed::None => i18n::t(i18n::MAC_LISTS_NONE),
        }
    }
}

/// Properties shown on rows and cards (the `Display properties` chips).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Props {
    pub priority: bool,
    pub id: bool,
    pub status: bool,
    pub labels: bool,
    pub project: bool,
    pub milestone: bool,
    pub due: bool,
    pub created: bool,
    pub updated: bool,
    pub links: bool,
    pub assignee: bool,
    pub time_in_status: bool,
}

impl Default for Props {
    fn default() -> Self {
        Props {
            priority: true,
            id: true,
            status: true,
            labels: true,
            project: true,
            milestone: false,
            due: true,
            created: true,
            updated: false,
            links: false,
            assignee: true,
            time_in_status: false,
        }
    }
}

impl Props {
    pub const NAMES: [i18n::Msg; 12] = [
        i18n::MAC_LISTS_PRIORITY,
        i18n::MAC_LISTS_ID,
        i18n::MAC_LISTS_STATUS,
        i18n::MAC_LISTS_LABELS,
        i18n::MAC_LISTS_PROJECT,
        i18n::MAC_LISTS_MILESTONE,
        i18n::MAC_LISTS_DUE_DATE,
        i18n::MAC_LISTS_CREATED2,
        i18n::MAC_LISTS_UPDATED,
        i18n::MAC_LISTS_LINKS,
        i18n::MAC_LISTS_ASSIGNEE,
        i18n::MAC_LISTS_TIME_IN_STATUS,
    ];
    /// The properties the display popover offers: those a list or board can actually draw
    /// (no milestone or link column exists).
    pub const SHOWN: [usize; 10] = [1, 2, 10, 0, 4, 6, 3, 11, 7, 8];
    pub fn get(&self, i: usize) -> bool {
        [
            self.priority,
            self.id,
            self.status,
            self.labels,
            self.project,
            self.milestone,
            self.due,
            self.created,
            self.updated,
            self.links,
            self.assignee,
            self.time_in_status,
        ][i]
    }
    pub fn toggle(&mut self, i: usize) {
        let f = [
            &mut self.priority,
            &mut self.id,
            &mut self.status,
            &mut self.labels,
            &mut self.project,
            &mut self.milestone,
            &mut self.due,
            &mut self.created,
            &mut self.updated,
            &mut self.links,
            &mut self.assignee,
            &mut self.time_in_status,
        ];
        let b = f.into_iter().nth(i).unwrap();
        *b = !*b;
    }
}

/// Display options popover state.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayOpts {
    pub grouping: Grouping,
    pub ordering: OrderBy,
    pub descending: bool,
    pub completed_recency: bool,
    pub completed: Completed,
    pub show_sub_issues: bool,
    pub show_empty_groups: bool,
    /// Whether a board draws the columns no card is in; if not, they join the hidden ones.
    pub show_empty_columns: bool,
    pub props: Props,
    /// Board layout. Only saved views read it: team pages encode list/board in the route.
    pub board: bool,
    /// A second level of groups in lists, and the rows (swimlanes) of a board.
    pub sub_grouping: Grouping,
    /// List sub-issues under their parent.
    pub nested: bool,
}

impl Default for DisplayOpts {
    fn default() -> Self {
        DisplayOpts {
            grouping: Grouping::Status,
            ordering: OrderBy::Priority,
            descending: false,
            completed_recency: false,
            completed: Completed::All,
            show_sub_issues: true,
            show_empty_groups: false,
            show_empty_columns: true,
            props: Props::default(),
            board: false,
            sub_grouping: Grouping::None,
            nested: false,
        }
    }
}

/// Stored form of a saved view (`View.filter`): the filter JSON plus a `display` object. Views
/// saved before display options existed have no `display`, and older clients ignore the extra key.
pub fn view_json(filter: &Filter, display: &DisplayOpts) -> String {
    let mut v: serde_json::Value = serde_json::from_str(&filter.to_json()).unwrap_or_default();
    v["display"] = serde_json::to_value(display).unwrap_or_default();
    v.to_string()
}

/// Display options stored with a saved view. `None` for old views and for values written by a
/// newer client that this one cannot read.
pub fn view_display(json: &str) -> Option<DisplayOpts> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    serde_json::from_value(v.get("display")?.clone()).ok()
}

/// Group a row belongs to for the current grouping.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GroupKey {
    Status(i64),
    Assignee(Option<Uuid>),
    Project(Option<Uuid>),
    Priority(i64),
    Cycle(Option<Uuid>),
    Label(Option<Uuid>),
    Parent(Option<Uuid>),
    Team(Option<Uuid>),
    Milestone(Option<Uuid>),
}

impl GroupKey {
    pub fn of(g: Grouping, r: &Row, l: &Lookup) -> Option<GroupKey> {
        Some(match g {
            Grouping::Status => GroupKey::Status(
                r.id_field("state_id")
                    .and_then(|s| l.states.get(&s))
                    .map_or(9, |s| s.kind),
            ),
            Grouping::Assignee => GroupKey::Assignee(r.id_field("assignee_id")),
            Grouping::Project => GroupKey::Project(r.id_field("project_id")),
            Grouping::Priority => GroupKey::Priority(r.int("priority")),
            Grouping::Cycle => GroupKey::Cycle(r.id_field("cycle_id")),
            Grouping::Label => GroupKey::Label(r.ids("label_ids").first().copied()),
            Grouping::None => return None,
            Grouping::Parent => GroupKey::Parent(r.id_field("parent_id")),
            Grouping::Team => GroupKey::Team(r.id_field("team_id")),
            Grouping::Milestone => GroupKey::Milestone(l.milestone_of.get(&r.id).copied()),
        })
    }
    /// Stable text of the group (remembered collapsed groups, board column preferences).
    pub fn slug(&self) -> String {
        let id = |o: &Option<Uuid>| o.map_or_else(|| "none".to_string(), |u| u.to_string());
        match self {
            GroupKey::Status(k) => format!("status:{k}"),
            GroupKey::Priority(p) => format!("priority:{p}"),
            GroupKey::Assignee(o) => format!("assignee:{}", id(o)),
            GroupKey::Project(o) => format!("project:{}", id(o)),
            GroupKey::Cycle(o) => format!("cycle:{}", id(o)),
            GroupKey::Label(o) => format!("label:{}", id(o)),
            GroupKey::Parent(o) => format!("parent:{}", id(o)),
            GroupKey::Team(o) => format!("team:{}", id(o)),
            GroupKey::Milestone(o) => format!("milestone:{}", id(o)),
        }
    }
    /// The grouping that produces this kind of key.
    pub fn grouping(&self) -> Grouping {
        match self {
            GroupKey::Status(_) => Grouping::Status,
            GroupKey::Priority(_) => Grouping::Priority,
            GroupKey::Assignee(_) => Grouping::Assignee,
            GroupKey::Project(_) => Grouping::Project,
            GroupKey::Cycle(_) => Grouping::Cycle,
            GroupKey::Label(_) => Grouping::Label,
            GroupKey::Parent(_) => Grouping::Parent,
            GroupKey::Team(_) => Grouping::Team,
            GroupKey::Milestone(_) => Grouping::Milestone,
        }
    }
    /// Sort rank of a group: stable, readable order (status: started first, as before).
    pub fn rank(&self, l: &Lookup) -> (i64, String) {
        let none_last = |o: &Option<Uuid>, name: Option<String>| match o {
            Some(_) => (0, name.unwrap_or_default().to_lowercase()),
            None => (1, String::new()),
        };
        match self {
            GroupKey::Status(k) => (
                [2, 1, 0, 3, 4].iter().position(|x| x == k).unwrap_or(9) as i64,
                String::new(),
            ),
            GroupKey::Priority(p) => (if *p == 0 { 9 } else { *p }, String::new()),
            GroupKey::Assignee(o) => none_last(o, o.map(|u| l.user_name(u))),
            GroupKey::Project(o) => none_last(
                o,
                o.and_then(|u| {
                    l.projects
                        .iter()
                        .find(|p| p.id == u)
                        .map(|p| p.name.clone())
                }),
            ),
            GroupKey::Cycle(o) => none_last(
                o,
                o.and_then(|u| {
                    l.cycles
                        .iter()
                        .find(|c| c.id == u)
                        .map(|c| format!("{:08}", 99_999_999 - c.number))
                }),
            ),
            GroupKey::Label(o) => {
                none_last(o, o.and_then(|u| l.labels.get(&u).map(|x| x.name.clone())))
            }
            GroupKey::Parent(o) => none_last(o, o.map(|u| l.parent_title(u))),
            GroupKey::Team(o) => none_last(o, o.and_then(|u| l.team(u).map(|t| t.name.clone()))),
            GroupKey::Milestone(o) => none_last(o, o.and_then(|u| l.milestones.get(&u).cloned())),
        }
    }
    pub fn name(&self, l: &Lookup) -> String {
        match self {
            GroupKey::Status(k) => crate::data::kind_label(*k).into(),
            GroupKey::Priority(p) => crate::data::priority_label(*p).into(),
            GroupKey::Assignee(Some(u)) => l.user_name(*u),
            GroupKey::Assignee(None) => i18n::t(i18n::MAC_LISTS_NO_ASSIGNEE).into(),
            GroupKey::Project(Some(u)) => l
                .projects
                .iter()
                .find(|p| p.id == *u)
                .map_or(i18n::t(i18n::MAC_LISTS_PROJECT).into(), |p| p.name.clone()),
            GroupKey::Project(None) => i18n::t(i18n::MAC_LISTS_NO_PROJECT).into(),
            GroupKey::Cycle(Some(u)) => l
                .cycles
                .iter()
                .find(|c| c.id == *u)
                .map_or(i18n::t(i18n::MAC_LISTS_CYCLE).into(), |c| c.name.clone()),
            GroupKey::Cycle(None) => i18n::t(i18n::MAC_LISTS_NO_CYCLE).into(),
            GroupKey::Label(Some(u)) => l
                .labels
                .get(u)
                .map_or(i18n::t(i18n::MAC_LISTS_LABEL).into(), |x| x.name.clone()),
            GroupKey::Label(None) => i18n::t(i18n::MAC_LISTS_NO_LABEL).into(),
            GroupKey::Parent(Some(u)) => l.parent_title(*u),
            GroupKey::Parent(None) => i18n::t(i18n::MAC_DATA_NO_PARENT).into(),
            GroupKey::Team(o) => o
                .and_then(|u| l.team(u).map(|t| t.name.clone()))
                .unwrap_or_else(|| i18n::t(i18n::MAC_DATA_NO_TEAM).into()),
            GroupKey::Milestone(Some(u)) => l
                .milestones
                .get(u)
                .cloned()
                .unwrap_or_else(|| i18n::t(i18n::MAC_LISTS_MILESTONE).into()),
            GroupKey::Milestone(None) => i18n::t(i18n::MAC_DATA_NO_MILESTONE).into(),
        }
    }
}

/// Row comparison for the `Ordering` option (ties fall back to the manual sort key).
pub fn order_cmp(d: &DisplayOpts, times: &Activity, a: &Row, b: &Row) -> std::cmp::Ordering {
    use std::cmp::Ordering as O;
    let pr = |r: &Row| match r.int("priority") {
        0 => 9,
        p => p,
    };
    let due = |r: &Row| {
        r.get("due_date")
            .and_then(Value::as_int)
            .unwrap_or(i64::MAX)
    };
    let o = match d.ordering {
        OrderBy::Priority => pr(a).cmp(&pr(b)),
        OrderBy::Updated => times.of(b).updated_at.cmp(&times.of(a).updated_at),
        OrderBy::TimeInStatus => times.of(a).state_since.cmp(&times.of(b).state_since),
        OrderBy::Created => b.int("created_at").cmp(&a.int("created_at")),
        OrderBy::Due => due(a).cmp(&due(b)),
        OrderBy::Title => a
            .str("title")
            .to_lowercase()
            .cmp(&b.str("title").to_lowercase()),
        OrderBy::Manual => O::Equal,
    };
    let o = if d.descending { o.reverse() } else { o };
    o.then_with(|| a.str("sort_key").cmp(b.str("sort_key")))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Header {
        kind: i64,
        count: usize,
    },
    /// Group header for any grouping other than status.
    Group {
        key: GroupKey,
        count: usize,
    },
    Issue(Uuid),
    /// A second-level group header inside a group.
    Sub {
        key: GroupKey,
        count: usize,
    },
    /// A deleted / archived row still fading out (`screens/shared/exit.rs`).
    Leaving(Uuid),
}
