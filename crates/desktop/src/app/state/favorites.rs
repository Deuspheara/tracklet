//! Favourites: starred issues, projects, views and cycles shown in the sidebar.
//!
//! Owns: `FavoritesState` (ordered list, toggle, reorder) and `FavKind`. Persisted per workspace
//! in `window.json` through `services::window_state` (local only, no server schema).
//! Entry points: `FavoritesState::toggle`, `move_to`, `contains`.
//! Not allowed: rendering (see `screens/shell`).
use crate::services::window_state::Favorite;
use uuid::Uuid;

/// What can be starred.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FavKind {
    Issue,
    Project,
    View,
    Cycle,
}

impl FavKind {
    /// Persisted name.
    pub fn name(self) -> &'static str {
        match self {
            FavKind::Issue => "issue",
            FavKind::Project => "project",
            FavKind::View => "view",
            FavKind::Cycle => "cycle",
        }
    }
    /// Inverse of [`FavKind::name`].
    pub fn parse(s: &str) -> Option<FavKind> {
        Some(match s {
            "issue" => FavKind::Issue,
            "project" => FavKind::Project,
            "view" => FavKind::View,
            "cycle" => FavKind::Cycle,
            _ => return None,
        })
    }
}

/// Ordered favourites of the current workspace.
#[derive(Clone, Default, Debug)]
pub struct FavoritesState {
    pub items: Vec<Favorite>,
    /// True once the user starred or unstarred something: the list then replaces the default one.
    pub touched: bool,
}

impl FavoritesState {
    /// Whether `(kind, id)` is starred.
    pub fn contains(&self, kind: FavKind, id: Uuid) -> bool {
        self.items
            .iter()
            .any(|f| f.id == id && f.kind == kind.name())
    }
    /// Star or unstar; true when it is now starred.
    pub fn toggle(&mut self, kind: FavKind, id: Uuid) -> bool {
        self.touched = true;
        if let Some(i) = self
            .items
            .iter()
            .position(|f| f.id == id && f.kind == kind.name())
        {
            self.items.remove(i);
            false
        } else {
            self.items.push(Favorite {
                kind: kind.name().into(),
                id,
            });
            true
        }
    }
    /// Drop favourites whose target no longer exists.
    pub fn retain(&mut self, mut keep: impl FnMut(FavKind, Uuid) -> bool) {
        self.items
            .retain(|f| FavKind::parse(&f.kind).is_some_and(|k| keep(k, f.id)));
    }
    /// Move the item at `from` so it sits before the item that is at `to` (`to == len` = last).
    pub fn move_to(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to > self.items.len() {
            return;
        }
        let item = self.items.remove(from);
        let at = if to > from { to - 1 } else { to };
        self.items.insert(at.min(self.items.len()), item);
        self.touched = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(f: &FavoritesState) -> Vec<u128> {
        f.items.iter().map(|x| x.id.as_u128()).collect()
    }

    #[test]
    fn toggle_adds_then_removes() {
        let mut f = FavoritesState::default();
        let id = Uuid::from_u128(1);
        assert!(f.toggle(FavKind::Project, id));
        assert!(f.contains(FavKind::Project, id));
        assert!(!f.contains(FavKind::Issue, id));
        assert!(!f.toggle(FavKind::Project, id));
        assert!(f.items.is_empty());
        assert!(f.touched);
    }

    #[test]
    fn move_to_reorders_with_insertion_semantics() {
        let mut f = FavoritesState::default();
        for n in 1..=4 {
            f.toggle(FavKind::Project, Uuid::from_u128(n));
        }
        f.move_to(0, 3); // before item 4 => [2,3,1,4]
        assert_eq!(ids(&f), vec![2, 3, 1, 4]);
        f.move_to(3, 0); // 4 to the front
        assert_eq!(ids(&f), vec![4, 2, 3, 1]);
        f.move_to(0, 4); // to the end
        assert_eq!(ids(&f), vec![2, 3, 1, 4]);
        f.move_to(9, 0);
        assert_eq!(ids(&f), vec![2, 3, 1, 4]);
    }
}
