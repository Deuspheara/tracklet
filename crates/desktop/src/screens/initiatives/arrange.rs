//! Which initiatives the list shows and how: the tab and the filter choose them, the grouping
//! puts them under headings, and inside a heading each is followed by those under it.
//!
//! Owns: `InitHeading`, `Tracklet::{initiatives_filtered, clear_initiative_filter,
//! arranged_initiatives, listed_initiatives}`.
//! Depends on: `data` (`initiative_outline`), `state`.
//! Not allowed: rendering.
use super::*;
use crate::data::{INITIATIVE_STATUSES, initiative_outline, priority_rank};

/// The heading of a group of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum InitHeading {
    Status(i64),
    Priority(i64),
    Label(Option<Uuid>),
    /// The one group of an ungrouped list.
    All,
}

/// A group: its heading and its initiatives with their depth in the outline.
pub(crate) type InitSection = (InitHeading, Vec<(usize, InitiativeRow)>);

impl Tracklet {
    pub(crate) fn initiatives_filtered(&self) -> bool {
        let ui = &self.init_ui;
        !(ui.status_filter.is_empty()
            && ui.priority_filter.is_empty()
            && ui.label_filter.is_empty())
    }

    pub(crate) fn clear_initiative_filter(&mut self, cx: &mut Context<Self>) {
        let ui = &mut self.init_ui;
        ui.status_filter.clear();
        ui.priority_filter.clear();
        ui.label_filter.clear();
        cx.notify();
    }

    /// The non-empty groups of the list. An initiative with several labels is under each.
    pub(crate) fn arranged_initiatives(&self) -> Vec<InitSection> {
        let ui = &self.init_ui;
        let mut rows = self.initiative_rows();
        rows.retain(|r| {
            ui.tab.shows(r.status)
                && (ui.status_filter.is_empty() || ui.status_filter.contains(&r.status))
                && (ui.priority_filter.is_empty() || ui.priority_filter.contains(&r.priority))
                && (ui.label_filter.is_empty()
                    || r.labels.iter().any(|l| ui.label_filter.contains(l)))
        });
        let headings: Vec<InitHeading> = match ui.group_by {
            InitGroup::Status => INITIATIVE_STATUSES.map(InitHeading::Status).to_vec(),
            InitGroup::Priority => {
                let mut p = [0, 1, 2, 3, 4];
                p.sort_by_key(|p| priority_rank(*p));
                p.map(InitHeading::Priority).to_vec()
            }
            InitGroup::Label => {
                let mut used: Vec<(&str, Uuid)> = rows
                    .iter()
                    .flat_map(|r| &r.labels)
                    .filter_map(|id| Some((self.lookup.labels.get(id)?.name.as_str(), *id)))
                    .collect();
                used.sort();
                used.dedup();
                let mut h: Vec<InitHeading> =
                    used.iter().map(|u| InitHeading::Label(Some(u.1))).collect();
                h.push(InitHeading::Label(None));
                h
            }
            InitGroup::Nothing => vec![InitHeading::All],
        };
        let known = |l: &Uuid| self.lookup.labels.contains_key(l);
        headings
            .into_iter()
            .filter_map(|h| {
                let group: Vec<InitiativeRow> = rows
                    .iter()
                    .filter(|r| match h {
                        InitHeading::Status(s) => r.status == s,
                        InitHeading::Priority(p) => r.priority == p,
                        InitHeading::Label(Some(l)) => r.labels.contains(&l),
                        InitHeading::Label(None) => !r.labels.iter().any(known),
                        InitHeading::All => true,
                    })
                    .cloned()
                    .collect();
                (!group.is_empty()).then(|| (h, initiative_outline(group)))
            })
            .collect()
    }

    /// The initiatives of the list in the order they show, each once: what the cursor walks.
    pub(crate) fn listed_initiatives(&self) -> Vec<InitiativeRow> {
        let mut seen = std::collections::HashSet::new();
        self.arranged_initiatives()
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .map(|(_, r)| r)
            .filter(|r| seen.insert(r.id))
            .collect()
    }
}
