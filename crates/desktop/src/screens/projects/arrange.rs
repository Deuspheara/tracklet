//! Which projects the list and the timeline show, in which order and under which headings.
//! Owns: `ProjGroup`, `ProjOrder`, `DepFilter`, `Heading`, `Tracklet::{shown_projects,
//! projects_filtered, grouped_projects}`.
//! Depends on: `state::PRow`.
//! Not allowed: rendering.
use super::*;
use crate::i18n;

/// What the list groups by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjGroup {
    Status,
    Priority,
    Label,
}

impl ProjGroup {
    pub(super) const ALL: [ProjGroup; 3] =
        [ProjGroup::Status, ProjGroup::Priority, ProjGroup::Label];
    pub(super) fn label(self) -> &'static str {
        match self {
            ProjGroup::Status => i18n::t(i18n::MAC_PROJECTS_STATUS),
            ProjGroup::Priority => i18n::t(i18n::MAC_PROJECTS_PRIORITY),
            ProjGroup::Label => i18n::t(i18n::MAC_PROJECTS_LABEL),
        }
    }
}

/// Order inside a group (the timeline orders by start date while this is `Name`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjOrder {
    Name,
    Priority,
    Target,
}

impl ProjOrder {
    pub(super) const ALL: [ProjOrder; 3] =
        [ProjOrder::Name, ProjOrder::Priority, ProjOrder::Target];
    pub(super) fn label(self) -> &'static str {
        match self {
            ProjOrder::Name => i18n::t(i18n::MAC_PROJECTS_DEFAULT_ORDER),
            ProjOrder::Priority => i18n::t(i18n::MAC_PROJECTS_BY_PRIORITY),
            ProjOrder::Target => i18n::t(i18n::MAC_PROJECTS_BY_TARGET_DATE),
        }
    }
}

/// A dependency condition of the filter; any of the chosen ones matches.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum DepFilter {
    Blocked,
    Blocking,
    Violated,
}

impl DepFilter {
    pub(super) const ALL: [DepFilter; 3] =
        [DepFilter::Blocked, DepFilter::Blocking, DepFilter::Violated];
    pub(super) fn label(self) -> &'static str {
        match self {
            DepFilter::Blocked => i18n::t(i18n::MAC_PROJECTS_BLOCKED),
            DepFilter::Blocking => i18n::t(i18n::MAC_PROJECTS_BLOCKING),
            DepFilter::Violated => i18n::t(i18n::MAC_PROJECTS_DEPENDENCY_BROKEN),
        }
    }
    fn matches(self, r: &PRow) -> bool {
        match self {
            DepFilter::Blocked => !r.blockers.is_empty(),
            DepFilter::Blocking => !r.blocking.is_empty(),
            DepFilter::Violated => r.violated,
        }
    }
}

/// The heading of a group of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Heading {
    Status(i64),
    Priority(i64),
    Label(Option<Uuid>),
}

impl Tracklet {
    pub(crate) fn projects_filtered(&self) -> bool {
        let p = &self.proj;
        !(p.status_filter.is_empty()
            && p.priority_filter.is_empty()
            && p.label_filter.is_empty()
            && p.dep_filter.is_empty())
    }

    /// The rows of the page on screen: its team's, filtered and ordered.
    pub(crate) fn shown_projects(&self) -> Vec<PRow> {
        let (team, f) = (self.view.team(), &self.proj);
        let mut rows: Vec<PRow> = self
            .project_rows()
            .into_iter()
            .filter(|r| team.is_none_or(|t| self.project_in_team(r.id, t)))
            .filter(|r| f.status_filter.is_empty() || f.status_filter.contains(&r.state))
            .filter(|r| f.priority_filter.is_empty() || f.priority_filter.contains(&r.priority))
            .filter(|r| {
                f.label_filter.is_empty() || r.labels.iter().any(|l| f.label_filter.contains(l))
            })
            .filter(|r| f.dep_filter.is_empty() || f.dep_filter.iter().any(|d| d.matches(r)))
            .collect();
        match f.order_by {
            ProjOrder::Name => {}
            ProjOrder::Priority => rows.sort_by_key(|r| priority_rank(r.priority)),
            ProjOrder::Target => rows.sort_by_key(|r| r.target.unwrap_or(i64::MAX)),
        }
        rows
    }

    /// The non-empty groups of the list. A project with several labels is under each.
    pub(crate) fn grouped_projects<'a>(&self, rows: &'a [PRow]) -> Vec<(Heading, Vec<&'a PRow>)> {
        let headings: Vec<Heading> = match self.proj.group_by {
            ProjGroup::Status => PSTATE_ORDER.map(Heading::Status).to_vec(),
            ProjGroup::Priority => [1, 2, 3, 4, 0].map(Heading::Priority).to_vec(),
            ProjGroup::Label => {
                let mut used: Vec<(&str, Uuid)> = rows
                    .iter()
                    .flat_map(|r| &r.labels)
                    .filter_map(|id| Some((self.lookup.labels.get(id)?.name.as_str(), *id)))
                    .collect();
                used.sort();
                used.dedup();
                let mut h: Vec<Heading> = used.iter().map(|u| Heading::Label(Some(u.1))).collect();
                h.push(Heading::Label(None));
                h
            }
        };
        headings
            .into_iter()
            .filter_map(|h| {
                let group: Vec<&PRow> = rows
                    .iter()
                    .filter(|r| match h {
                        Heading::Status(s) => r.state == s,
                        Heading::Priority(p) => r.priority == p,
                        Heading::Label(Some(l)) => r.labels.contains(&l),
                        Heading::Label(None) => r.labels.is_empty(),
                    })
                    .collect();
                (!group.is_empty()).then_some((h, group))
            })
            .collect()
    }
}
