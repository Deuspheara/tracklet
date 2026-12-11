//! Filter vocabulary: fields, operators, values and the single clause a filter chip shows.
//! Owns: `FilterField`, `Op`, `Val`, `Clause` and their words and stored form. What a clause
//! matches is in `filter_match`; the whole filter (groups, legacy keys, saved JSON) in `filter_set`.
//! Entry points: `Clause::describe`, `Val::label`.
use super::filter_match::{date_label, relation_label};
use super::format::{kind_name, priority_name};
use super::lookup::Lookup;
use crate::i18n;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterField {
    Status,
    Assignee,
    Creator,
    Priority,
    Label,
    Project,
    Cycle,
    Due,
    Title,
    /// Days the issue has had its current status.
    TimeInStatus,
    /// Waiting in a triage queue (such issues are listed elsewhere only when asked for here).
    Triage,
    Estimate,
    Milestone,
    /// The agent an issue is delegated to.
    Delegate,
    /// Who follows it: creator, assignee, commenter (for me, also my own choices).
    Subscriber,
    Relation,
    /// Pull requests and files on it.
    Links,
    Created,
    /// When it was finished.
    Completed,
    /// Made by a click in the insights panel (not offered by the filter menu).
    Team,
}

impl FilterField {
    pub const ALL: [FilterField; 19] = [
        FilterField::Status,
        FilterField::Assignee,
        FilterField::Creator,
        FilterField::Priority,
        FilterField::Label,
        FilterField::Project,
        FilterField::Cycle,
        FilterField::Due,
        FilterField::TimeInStatus,
        FilterField::Triage,
        FilterField::Estimate,
        FilterField::Milestone,
        FilterField::Delegate,
        FilterField::Subscriber,
        FilterField::Relation,
        FilterField::Links,
        FilterField::Created,
        FilterField::Completed,
        FilterField::Title,
    ];
    pub fn name(self) -> &'static str {
        match self {
            FilterField::Status => i18n::t(i18n::MAC_LISTS_STATUS),
            FilterField::Assignee => i18n::t(i18n::MAC_LISTS_ASSIGNEE),
            FilterField::Creator => i18n::t(i18n::MAC_LISTS_CREATOR),
            FilterField::Priority => i18n::t(i18n::MAC_LISTS_PRIORITY),
            FilterField::Label => i18n::t(i18n::MAC_LISTS_LABELS),
            FilterField::Project => i18n::t(i18n::MAC_LISTS_PROJECT),
            FilterField::Cycle => i18n::t(i18n::MAC_LISTS_CYCLE),
            FilterField::Due => i18n::t(i18n::MAC_LISTS_DUE_DATE),
            FilterField::Title => i18n::t(i18n::MAC_LISTS_CONTENT),
            FilterField::Team => i18n::t(i18n::MAC_LISTS_TEAM),
            FilterField::TimeInStatus => i18n::t(i18n::MAC_LISTS_TIME_IN_STATUS),
            FilterField::Triage => i18n::t(i18n::MAC_LISTS_TRIAGE),
            FilterField::Estimate => i18n::t(i18n::MAC_LISTS_ESTIMATE),
            FilterField::Milestone => i18n::t(i18n::MAC_LISTS_MILESTONE),
            FilterField::Delegate => i18n::t(i18n::MAC_LISTS_DELEGATE),
            FilterField::Subscriber => i18n::t(i18n::MAC_LISTS_SUBSCRIBER),
            FilterField::Relation => i18n::t(i18n::MAC_LISTS_RELATIONS),
            FilterField::Links => i18n::t(i18n::MAC_LISTS_LINKS),
            FilterField::Created => i18n::t(i18n::MAC_LISTS_CREATED_DATE),
            FilterField::Completed => i18n::t(i18n::MAC_LISTS_COMPLETED_DATE),
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            FilterField::Status => "status-progress",
            FilterField::Assignee | FilterField::Creator => "circle-user-round",
            FilterField::Priority => "priority-high",
            FilterField::Label => "label-oval",
            FilterField::Project => "box",
            FilterField::Cycle => "refresh-cw",
            FilterField::Due => "calendar",
            FilterField::Title => "file-text",
            FilterField::Team => "users",
            FilterField::TimeInStatus => "clock",
            FilterField::Triage => "inbox",
            FilterField::Estimate => "target",
            FilterField::Milestone => "diamond",
            FilterField::Delegate => "bot",
            FilterField::Subscriber => "bell",
            FilterField::Relation => "link",
            FilterField::Links => "paperclip",
            FilterField::Created | FilterField::Completed => "calendar",
        }
    }
    fn key(self) -> &'static str {
        match self {
            FilterField::Status => "status",
            FilterField::Assignee => "assignee",
            FilterField::Creator => "creator",
            FilterField::Priority => "priority",
            FilterField::Label => "label",
            FilterField::Project => "project",
            FilterField::Cycle => "cycle",
            FilterField::Due => "due",
            FilterField::Title => "title",
            FilterField::Team => "team",
            FilterField::TimeInStatus => "time_in_status",
            FilterField::Triage => "triage",
            FilterField::Estimate => "estimate",
            FilterField::Milestone => "milestone",
            FilterField::Delegate => "delegate",
            FilterField::Subscriber => "subscriber",
            FilterField::Relation => "relation",
            FilterField::Links => "links",
            FilterField::Created => "created",
            FilterField::Completed => "completed",
        }
    }
    fn from_key(k: &str) -> Option<FilterField> {
        FilterField::ALL
            .into_iter()
            .chain([FilterField::Team])
            .find(|f| f.key() == k)
    }
    /// Operators offered in the operator menu.
    pub fn ops(self) -> &'static [Op] {
        match self {
            FilterField::Label => &[Op::Any, Op::All, Op::NoneOf],
            _ => &[Op::Is, Op::IsNot],
        }
    }
    /// Whether evaluating it needs `Facts`.
    pub fn needs_facts(self) -> bool {
        matches!(
            self,
            FilterField::Milestone
                | FilterField::Subscriber
                | FilterField::Relation
                | FilterField::Links
        )
    }
    pub fn default_op(self) -> Op {
        self.ops()[0]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Is,
    IsNot,
    Any,
    All,
    NoneOf,
}

impl Op {
    fn key(self) -> &'static str {
        match self {
            Op::Is => i18n::t(i18n::MAC_LISTS_IS),
            Op::IsNot => "is_not",
            Op::Any => "any",
            Op::All => "all",
            Op::NoneOf => "none",
        }
    }
    fn from_key(k: &str) -> Option<Op> {
        [Op::Is, Op::IsNot, Op::Any, Op::All, Op::NoneOf]
            .into_iter()
            .find(|o| o.key() == k)
    }
    /// Operator text in a chip: `is`, `is not`, `include any of`, ... (plural when several values).
    pub fn label(self, field: FilterField, n: usize) -> &'static str {
        match (field, self, n > 1) {
            (FilterField::Created | FilterField::Completed, Op::Is, _) => {
                i18n::t(i18n::MAC_LISTS_AFTER)
            }
            (FilterField::Created | FilterField::Completed, Op::IsNot, _) => {
                i18n::t(i18n::MAC_LISTS_BEFORE)
            }
            (FilterField::TimeInStatus, Op::Is, _) => i18n::t(i18n::MAC_LISTS_IS_OVER),
            (FilterField::TimeInStatus, Op::IsNot, _) => i18n::t(i18n::MAC_LISTS_IS_UNDER),
            (FilterField::Title, Op::Is, _) => i18n::t(i18n::MAC_LISTS_CONTAINS),
            (FilterField::Title, Op::IsNot, _) => i18n::t(i18n::MAC_LISTS_DOES_NOT_CONTAIN),
            (_, Op::Is, false) => i18n::t(i18n::MAC_LISTS_IS),
            (_, Op::Is, true) => i18n::t(i18n::MAC_LISTS_IS_ANY_OF),
            (_, Op::IsNot, false) => i18n::t(i18n::MAC_LISTS_IS_NOT),
            (_, Op::IsNot, true) => i18n::t(i18n::MAC_LISTS_IS_NONE_OF),
            (_, Op::Any, false) => i18n::t(i18n::MAC_LISTS_INCLUDE),
            (_, Op::Any, true) => i18n::t(i18n::MAC_LISTS_INCLUDE_ANY_OF),
            (_, Op::All, _) => i18n::t(i18n::MAC_LISTS_INCLUDE_ALL_OF),
            (_, Op::NoneOf, _) => i18n::t(i18n::MAC_LISTS_DO_NOT_INCLUDE),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Id(Uuid),
    Int(i64),
    Me,
    /// "No assignee", "No label", "No project", "No cycle".
    Unset,
    /// Due presets (`overdue`, `today`, `week`, `none`) and title text.
    Text(String),
}

impl Val {
    fn to_json(&self) -> serde_json::Value {
        match self {
            Val::Id(u) => serde_json::json!(u),
            Val::Int(i) => serde_json::json!(i),
            Val::Me => serde_json::json!("me"),
            Val::Unset => serde_json::json!("none"),
            Val::Text(t) => serde_json::json!({ "t": t }),
        }
    }
    fn from_json(v: &serde_json::Value) -> Option<Val> {
        if let Some(i) = v.as_i64() {
            return Some(Val::Int(i));
        }
        if let Some(s) = v.as_str() {
            return Some(match s {
                "me" => Val::Me,
                "none" => Val::Unset,
                _ => Val::Id(Uuid::parse_str(s).ok()?),
            });
        }
        v["t"].as_str().map(|t| Val::Text(t.to_string()))
    }
    pub fn label(&self, field: FilterField, l: &Lookup) -> String {
        match self {
            Val::Me => i18n::t(i18n::MAC_LISTS_ME).into(),
            Val::Unset => match field {
                FilterField::Estimate => i18n::t(i18n::MAC_LISTS_NO_ESTIMATE).into(),
                FilterField::Milestone => i18n::t(i18n::MAC_LISTS_NO_MILESTONE).into(),
                FilterField::Delegate => i18n::t(i18n::MAC_LISTS_NOT_DELEGATED).into(),
                FilterField::Assignee => i18n::t(i18n::MAC_LISTS_NO_ASSIGNEE).into(),
                FilterField::Label => i18n::t(i18n::MAC_LISTS_NO_LABEL).into(),
                FilterField::Project => i18n::t(i18n::MAC_LISTS_NO_PROJECT).into(),
                _ => i18n::t(i18n::MAC_LISTS_NONE).into(),
            },
            Val::Int(i) => match field {
                FilterField::Status => kind_name(*i).into(),
                FilterField::Estimate => i.to_string(),
                FilterField::TimeInStatus if *i == 1 => i18n::t(i18n::MAC_LISTS_ONE_DAY).into(),
                FilterField::TimeInStatus => i18n::fill(i18n::t(i18n::MAC_LISTS_N_DAYS), "n", i),
                _ => priority_name(*i).into(),
            },
            Val::Text(t) => match (field, t.as_str()) {
                (FilterField::Triage, _) => i18n::t(i18n::MAC_LISTS_IN_TRIAGE).into(),
                (FilterField::Relation, k) => relation_label(k).into(),
                (FilterField::Links, "pull_request") => {
                    i18n::t(i18n::MAC_LISTS_PULL_REQUEST).into()
                }
                (FilterField::Links, "file") => i18n::t(i18n::MAC_LISTS_FILE).into(),
                (FilterField::Links, _) => i18n::t(i18n::MAC_LISTS_NO_LINKS).into(),
                (FilterField::Created | FilterField::Completed, d) => date_label(d),
                (FilterField::Due, "overdue") => i18n::t(i18n::MAC_LISTS_OVERDUE).into(),
                (FilterField::Due, "today") => i18n::t(i18n::MAC_LISTS_TODAY).into(),
                (FilterField::Due, "week") => i18n::t(i18n::MAC_LISTS_NEXT7_DAYS).into(),
                (FilterField::Due, "none") => i18n::t(i18n::MAC_LISTS_NO_DUE_DATE).into(),
                _ => t.clone(),
            },
            Val::Id(u) => match field {
                FilterField::Label => l.labels.get(u).map(|x| x.name.clone()),
                FilterField::Project => l
                    .projects
                    .iter()
                    .find(|p| p.id == *u)
                    .map(|p| p.name.clone()),
                FilterField::Cycle => l.cycles.iter().find(|c| c.id == *u).map(|c| c.name.clone()),
                FilterField::Team => l.team(*u).map(|t| t.name.clone()),
                FilterField::Milestone => l.milestones.get(u).cloned(),
                _ => Some(if *u == l.me {
                    i18n::t(i18n::MAC_LISTS_ME).into()
                } else {
                    l.user_name(*u)
                }),
            }
            .unwrap_or_else(|| i18n::t(i18n::MAC_LISTS_UNKNOWN).into()),
        }
    }
}

/// One filter chip: `field operator value(s)`.
#[derive(Clone, PartialEq, Debug)]
pub struct Clause {
    pub field: FilterField,
    pub op: Op,
    pub vals: Vec<Val>,
}

impl Clause {
    pub fn new(field: FilterField, vals: Vec<Val>) -> Clause {
        Clause {
            field,
            op: field.default_op(),
            vals,
        }
    }
    pub fn toggle(&mut self, v: Val) {
        if let Some(i) = self.vals.iter().position(|x| *x == v) {
            self.vals.remove(i);
        } else {
            self.vals.push(v);
        }
    }
    pub(super) fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "f": self.field.key(), "o": self.op.key(),
            "v": self.vals.iter().map(Val::to_json).collect::<Vec<_>>(),
        })
    }
    pub(super) fn from_json(v: &serde_json::Value) -> Option<Clause> {
        Some(Clause {
            field: FilterField::from_key(v["f"].as_str()?)?,
            op: Op::from_key(v["o"].as_str()?)?,
            vals: v["v"]
                .as_array()?
                .iter()
                .filter_map(Val::from_json)
                .collect(),
        })
    }
    /// `Assignee is Me` (saved view names, chips in plain text).
    pub fn describe(&self, l: &Lookup) -> String {
        format!(
            "{} {} {}",
            self.field.name(),
            self.op.label(self.field, self.vals.len()),
            self.vals
                .iter()
                .map(|v| v.label(self.field, l))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}
