//! Saved-view scope (personal / team / workspace) and the sidebar row shape.
//! Owns: `ViewScope`, `SidebarView`. Pure data, no gpui.
use crate::i18n;
use uuid::Uuid;

/// Who can see a saved view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewScope {
    Personal,
    Team,
    Workspace,
}

impl ViewScope {
    pub fn label(self) -> &'static str {
        match self {
            ViewScope::Personal => i18n::t(i18n::MAC_LISTS_PERSONAL),
            ViewScope::Team => i18n::t(i18n::MAC_LISTS_TEAM),
            ViewScope::Workspace => i18n::t(i18n::MAC_LISTS_WORKSPACE),
        }
    }
    /// Position in lists of views: workspace first, then team, then personal.
    pub fn rank(self) -> u8 {
        match self {
            ViewScope::Workspace => 0,
            ViewScope::Team => 1,
            ViewScope::Personal => 2,
        }
    }
    /// `(shared, team_id)` for the `View` entity.
    pub fn fields(self, team: Option<Uuid>) -> (bool, Option<Uuid>) {
        match self {
            ViewScope::Personal => (false, None),
            ViewScope::Team => (true, team),
            ViewScope::Workspace => (true, None),
        }
    }
    /// Scope of a stored view.
    pub fn of(shared: bool, team: Option<Uuid>) -> ViewScope {
        match (shared, team) {
            (false, _) => ViewScope::Personal,
            (true, Some(_)) => ViewScope::Team,
            (true, None) => ViewScope::Workspace,
        }
    }
}

/// One saved view as the sidebar lists it.
#[derive(Clone, Debug)]
pub struct SidebarView {
    pub id: Uuid,
    pub name: String,
    pub scope: ViewScope,
    pub mine: bool,
}
