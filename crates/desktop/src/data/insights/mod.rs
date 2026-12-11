//! Insights data: what can be measured and sliced, as pure data over the issues of a view.
//!
//! Owns: `Measure`, `Dimension`, `Key`, `Config`. Submodules: `facts` (one compact record per
//! issue, read from the pool), `aggregate` (the breakdown), `trend` (created vs completed).
//! Entry points: `collect`, `aggregate`, `trend`.
//! Not allowed: gpui, state or mutation (collection runs on a background thread).
mod aggregate;
mod facts;
mod trend;

#[cfg(test)]
mod tests;

pub use aggregate::*;
pub use facts::*;
pub use trend::*;

use super::filter::{FilterField, Val};
use super::format::{kind_label, priority_label};
use super::lookup::Lookup;
use crate::i18n;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What a column of the chart measures.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    #[default]
    Count,
    Estimate,
    /// Created to completed, median.
    LeadTime,
    /// First started to completed, median.
    CycleTime,
}

impl Measure {
    pub const ALL: [Measure; 4] = [
        Measure::Count,
        Measure::Estimate,
        Measure::LeadTime,
        Measure::CycleTime,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Measure::Count => i18n::t(i18n::MAC_INSIGHTS_ISSUE_COUNT),
            Measure::Estimate => i18n::t(i18n::MAC_INSIGHTS_ESTIMATE_POINTS),
            Measure::LeadTime => i18n::t(i18n::MAC_INSIGHTS_LEAD_TIME),
            Measure::CycleTime => i18n::t(i18n::MAC_INSIGHTS_CYCLE_TIME),
        }
    }
    /// A median duration: it needs completion dates and does not add up across segments.
    pub fn is_duration(self) -> bool {
        matches!(self, Measure::LeadTime | Measure::CycleTime)
    }
    /// A value of this measure as text (`12`, `4.2 d`, `5 h`).
    pub fn format(self, v: f64) -> String {
        if !self.is_duration() {
            return format!("{}", v.round() as i64);
        }
        format_days(v)
    }
}

/// A duration given in days.
pub fn format_days(d: f64) -> String {
    if d <= 0. {
        i18n::fill(i18n::t(i18n::MAC_INSIGHTS_DAYS), "count", 0)
    } else if d < 1. {
        format!("{} h", (d * 24.).round().max(1.) as i64)
    } else if d < 10. {
        let s = format!("{d:.1}");
        i18n::fill(
            i18n::t(i18n::MAC_INSIGHTS_DAYS),
            "count",
            s.strip_suffix(".0").unwrap_or(&s),
        )
    } else {
        i18n::fill(i18n::t(i18n::MAC_INSIGHTS_DAYS), "count", d.round() as i64)
    }
}

/// A property issues are grouped by.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Status,
    Assignee,
    Priority,
    Label,
    Project,
    Cycle,
    Team,
}

impl Dimension {
    pub const ALL: [Dimension; 7] = [
        Dimension::Status,
        Dimension::Assignee,
        Dimension::Priority,
        Dimension::Label,
        Dimension::Project,
        Dimension::Cycle,
        Dimension::Team,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Dimension::Status => i18n::t(i18n::MAC_INSIGHTS_STATUS),
            Dimension::Assignee => i18n::t(i18n::MAC_INSIGHTS_ASSIGNEE),
            Dimension::Priority => i18n::t(i18n::MAC_INSIGHTS_PRIORITY),
            Dimension::Label => i18n::t(i18n::MAC_INSIGHTS_LABEL),
            Dimension::Project => i18n::t(i18n::MAC_INSIGHTS_PROJECT),
            Dimension::Cycle => i18n::t(i18n::MAC_INSIGHTS_CYCLE),
            Dimension::Team => i18n::t(i18n::MAC_INSIGHTS_TEAM),
        }
    }
    /// The filter chip a click on a value of this dimension makes.
    pub fn field(self) -> FilterField {
        match self {
            Dimension::Status => FilterField::Status,
            Dimension::Assignee => FilterField::Assignee,
            Dimension::Priority => FilterField::Priority,
            Dimension::Label => FilterField::Label,
            Dimension::Project => FilterField::Project,
            Dimension::Cycle => FilterField::Cycle,
            Dimension::Team => FilterField::Team,
        }
    }
}

/// One value of a dimension.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Key {
    /// A status kind or a priority.
    Num(i64),
    Id(Uuid),
    /// No assignee / label / project / cycle.
    Unset,
}

impl Key {
    /// The filter value selecting issues with this key.
    pub fn val(self) -> Val {
        match self {
            Key::Num(n) => Val::Int(n),
            Key::Id(u) => Val::Id(u),
            Key::Unset => Val::Unset,
        }
    }
    /// Display name of this value of `dim`.
    pub fn label(self, dim: Dimension, l: &Lookup) -> String {
        match (self, dim) {
            (Key::Num(k), Dimension::Status) => kind_label(k).into(),
            (Key::Num(p), _) => priority_label(p).into(),
            (Key::Unset, Dimension::Assignee) => i18n::t(i18n::MAC_INSIGHTS_NO_ASSIGNEE).into(),
            (Key::Unset, Dimension::Label) => i18n::t(i18n::MAC_INSIGHTS_NO_LABEL).into(),
            (Key::Unset, Dimension::Project) => i18n::t(i18n::MAC_INSIGHTS_NO_PROJECT).into(),
            (Key::Unset, Dimension::Cycle) => i18n::t(i18n::MAC_INSIGHTS_NO_CYCLE).into(),
            (Key::Unset, _) => i18n::t(i18n::MAC_INSIGHTS_NONE).into(),
            (Key::Id(u), Dimension::Assignee) => l.user_name(u),
            (Key::Id(u), Dimension::Label) => l.labels.get(&u).map_or_else(
                || i18n::t(i18n::MAC_INSIGHTS_UNKNOWN).into(),
                |x| x.name.clone(),
            ),
            (Key::Id(u), Dimension::Project) => l.projects.iter().find(|p| p.id == u).map_or_else(
                || i18n::t(i18n::MAC_INSIGHTS_ARCHIVED_PROJECT).into(),
                |p| p.name.clone(),
            ),
            (Key::Id(u), Dimension::Cycle) => l.cycles.iter().find(|c| c.id == u).map_or_else(
                || i18n::t(i18n::MAC_INSIGHTS_UNKNOWN).into(),
                |c| match l.team(c.team).filter(|_| l.teams.len() > 1) {
                    Some(t) => format!("{} · {}", t.key, c.name),
                    None => c.name.clone(),
                },
            ),
            (Key::Id(u), Dimension::Team) => l.team(u).map_or_else(
                || i18n::t(i18n::MAC_INSIGHTS_UNKNOWN).into(),
                |t| t.name.clone(),
            ),
            (Key::Id(_), _) => i18n::t(i18n::MAC_INSIGHTS_UNKNOWN).into(),
        }
    }
}

/// What the breakdown shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Config {
    pub measure: Measure,
    pub slice: Dimension,
    pub segment: Option<Dimension>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            measure: Measure::Count,
            slice: Dimension::Status,
            segment: None,
        }
    }
}

impl Config {
    /// The segment that applies: none for medians (they do not stack) or the slice itself.
    pub fn effective_segment(&self) -> Option<Dimension> {
        self.segment
            .filter(|s| *s != self.slice && !self.measure.is_duration())
    }
}
