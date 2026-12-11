//! Inbox filters as data: which notifications pass the type / project / priority / status type
//! picks, and the choices each dimension offers.
//!
//! Owns: `InboxFilters`, `FilterDim`, `FilterValue`, `IssueFacts`.
//! Entry points: `InboxFilters::{matches, toggle, active}`, `FilterDim::choices`.
//! Not allowed: rendering.
use super::*;
use crate::i18n;
use row::kind_label;

/// What the filtered list can be narrowed by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterDim {
    Kind,
    /// Who acted.
    Actor,
    Project,
    Priority,
    Status,
}

/// One picked value (`Project(None)` = issues without a project).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterValue {
    Kind(i64),
    Actor(ActorPick),
    Project(Option<Uuid>),
    Priority(i64),
    Status(i64),
}

/// The issue behind a notification, as far as the filters care.
#[derive(Clone, Copy, Debug)]
pub struct IssueFacts {
    pub project: Option<Uuid>,
    pub priority: i64,
    pub status_kind: i64,
}

/// Who acted: any person, any agent, or one of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActorPick {
    People,
    Agents,
    One(Uuid),
}

/// Who a notification is from.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub id: Uuid,
    pub agent: bool,
}

/// At most one value per dimension; all picked dimensions must match.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct InboxFilters {
    pub kind: Option<i64>,
    pub actor: Option<ActorPick>,
    pub project: Option<Option<Uuid>>,
    pub priority: Option<i64>,
    pub status: Option<i64>,
}

impl FilterDim {
    /// Menu order.
    pub(super) const ALL: [FilterDim; 5] = [
        FilterDim::Kind,
        FilterDim::Project,
        FilterDim::Priority,
        FilterDim::Status,
        FilterDim::Actor,
    ];

    /// Menu entry and chip prefix.
    pub(super) fn title(self) -> &'static str {
        match self {
            FilterDim::Kind => i18n::t(i18n::MAC_LISTS_NOTIFICATION_TYPE),
            FilterDim::Actor => i18n::t(i18n::MAC_LISTS_FROM),
            FilterDim::Project => i18n::t(i18n::MAC_LISTS_PROJECT),
            FilterDim::Priority => i18n::t(i18n::MAC_LISTS_ISSUE_PRIORITY),
            FilterDim::Status => i18n::t(i18n::MAC_LISTS_ISSUE_STATUS_TYPE),
        }
    }

    fn short(self) -> &'static str {
        match self {
            FilterDim::Kind => i18n::t(i18n::MAC_LISTS_TYPE),
            FilterDim::Actor => i18n::t(i18n::MAC_LISTS_FROM),
            FilterDim::Project => i18n::t(i18n::MAC_LISTS_PROJECT),
            FilterDim::Priority => i18n::t(i18n::MAC_LISTS_PRIORITY),
            FilterDim::Status => i18n::t(i18n::MAC_LISTS_STATUS),
        }
    }

    /// Icon of the menu entry.
    pub(super) fn icon(self) -> &'static str {
        match self {
            FilterDim::Kind => "bell",
            FilterDim::Actor => "users",
            FilterDim::Project => "box",
            FilterDim::Priority => "chart-line",
            FilterDim::Status => "circle-dot",
        }
    }

    /// The values offered for this dimension, with their labels.
    pub(super) fn choices(self, lookup: &Lookup) -> Vec<(FilterValue, String)> {
        match self {
            FilterDim::Kind => [
                KIND_ASSIGNED,
                KIND_MENTION,
                KIND_STATUS,
                KIND_COMMENT,
                KIND_REACTION,
                KIND_REMINDER,
                KIND_COMPLETED,
                KIND_DOCUMENT,
            ]
            .map(|k| (FilterValue::Kind(k), kind_label(k).to_string()))
            .to_vec(),
            FilterDim::Actor => {
                let mut users: Vec<_> = lookup.users.values().collect();
                users.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
                [
                    (
                        FilterValue::Actor(ActorPick::People),
                        i18n::t(i18n::MAC_LISTS_ANY_PERSON).into(),
                    ),
                    (
                        FilterValue::Actor(ActorPick::Agents),
                        i18n::t(i18n::MAC_LISTS_ANY_AGENT).into(),
                    ),
                ]
                .into_iter()
                .chain(
                    users
                        .into_iter()
                        .map(|u| (FilterValue::Actor(ActorPick::One(u.id)), u.name.clone())),
                )
                .collect()
            }
            FilterDim::Project => std::iter::once((
                FilterValue::Project(None),
                i18n::t(i18n::MAC_LISTS_NO_PROJECT).into(),
            ))
            .chain(
                lookup
                    .projects
                    .iter()
                    .map(|p| (FilterValue::Project(Some(p.id)), p.name.clone())),
            )
            .collect(),
            // Urgent first, "No priority" last.
            FilterDim::Priority => [1, 2, 3, 4, 0]
                .map(|p| {
                    (
                        FilterValue::Priority(p),
                        crate::data::priority_label(p).to_string(),
                    )
                })
                .to_vec(),
            FilterDim::Status => (model::STATE_BACKLOG..=model::STATE_CANCELED)
                .map(|k| {
                    (
                        FilterValue::Status(k),
                        crate::data::kind_label(k).to_string(),
                    )
                })
                .collect(),
        }
    }
}

impl InboxFilters {
    /// The picked value of a dimension.
    pub fn picked(&self, dim: FilterDim) -> Option<FilterValue> {
        match dim {
            FilterDim::Kind => self.kind.map(FilterValue::Kind),
            FilterDim::Actor => self.actor.map(FilterValue::Actor),
            FilterDim::Project => self.project.map(FilterValue::Project),
            FilterDim::Priority => self.priority.map(FilterValue::Priority),
            FilterDim::Status => self.status.map(FilterValue::Status),
        }
    }

    /// Pick `value`; picking the active value again clears its dimension.
    pub fn toggle(&mut self, value: FilterValue) {
        fn flip<T: PartialEq>(slot: &mut Option<T>, v: T) {
            *slot = (slot.as_ref() != Some(&v)).then_some(v);
        }
        match value {
            FilterValue::Kind(k) => flip(&mut self.kind, k),
            FilterValue::Actor(a) => flip(&mut self.actor, a),
            FilterValue::Project(p) => flip(&mut self.project, p),
            FilterValue::Priority(p) => flip(&mut self.priority, p),
            FilterValue::Status(s) => flip(&mut self.status, s),
        }
    }

    /// Remove the pick of one dimension.
    pub fn clear(&mut self, dim: FilterDim) {
        if let Some(v) = self.picked(dim) {
            self.toggle(v);
        }
    }

    /// Chips of the active filters: dimension and `Type: Mentions` style text.
    pub(super) fn active(&self, lookup: &Lookup) -> Vec<(FilterDim, String)> {
        FilterDim::ALL
            .into_iter()
            .filter_map(|dim| {
                let value = self.picked(dim)?;
                let label = dim
                    .choices(lookup)
                    .into_iter()
                    .find(|(v, _)| *v == value)
                    .map_or_else(|| i18n::t(i18n::MAC_LISTS_UNKNOWN).to_string(), |(_, l)| l);
                Some((dim, format!("{}: {label}", dim.short())))
            })
            .collect()
    }

    /// Whether a notification of `kind` from `actor` about `issue` passes. Issue filters hide
    /// notifications whose issue is unknown.
    pub fn matches(&self, kind: i64, actor: Actor, issue: Option<IssueFacts>) -> bool {
        if self.kind.is_some_and(|k| k != kind) {
            return false;
        }
        let from = |pick| match pick {
            ActorPick::People => !actor.agent,
            ActorPick::Agents => actor.agent,
            ActorPick::One(id) => actor.id == id,
        };
        if !self.actor.is_none_or(from) {
            return false;
        }
        if self.project.is_none() && self.priority.is_none() && self.status.is_none() {
            return true;
        }
        issue.is_some_and(|i| {
            self.project.is_none_or(|p| p == i.project)
                && self.priority.is_none_or(|p| p == i.priority)
                && self.status.is_none_or(|s| s == i.status_kind)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: Actor = Actor {
        id: Uuid::from_u128(9),
        agent: false,
    };

    const FACTS: IssueFacts = IssueFacts {
        project: None,
        priority: 1,
        status_kind: 2,
    };

    #[test]
    fn matches_every_picked_dimension() {
        let mut f = InboxFilters::default();
        assert!(f.matches(KIND_MENTION, ANA, None));
        f.toggle(FilterValue::Priority(1));
        f.toggle(FilterValue::Status(2));
        f.toggle(FilterValue::Project(None));
        assert!(f.matches(KIND_MENTION, ANA, Some(FACTS)));
        assert!(!f.matches(KIND_MENTION, ANA, None), "no issue to compare");
        f.toggle(FilterValue::Kind(KIND_COMMENT));
        assert!(!f.matches(KIND_MENTION, ANA, Some(FACTS)));
        f.clear(FilterDim::Kind);
        f.toggle(FilterValue::Project(Some(Uuid::from_u128(1))));
        assert!(!f.matches(KIND_MENTION, ANA, Some(FACTS)));
        let mut from = InboxFilters::default();
        from.toggle(FilterValue::Actor(ActorPick::Agents));
        assert!(!from.matches(KIND_MENTION, ANA, None));
        from.toggle(FilterValue::Actor(ActorPick::One(ANA.id)));
        assert!(from.matches(KIND_MENTION, ANA, None));
    }

    #[test]
    fn toggle_replaces_then_clears() {
        let mut f = InboxFilters::default();
        f.toggle(FilterValue::Priority(1));
        f.toggle(FilterValue::Priority(2));
        assert_eq!(f.priority, Some(2));
        f.toggle(FilterValue::Priority(2));
        assert_eq!(f, InboxFilters::default());
    }
}
