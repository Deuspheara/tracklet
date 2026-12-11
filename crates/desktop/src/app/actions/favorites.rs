//! Favourites: star/unstar the current issue, project, view or cycle, reorder, open from the sidebar.
//!
//! Owns: `impl Tracklet` methods `favorite_target`, `toggle_favorite`, `toggle_favorite_current`,
//! `move_favorite`, `open_favorite`. State lives in `app/state/favorites.rs`; it is persisted by
//! `shell.rs` (local only). Not allowed: rendering.
use crate::app::{EntityMenu, EntityTarget, FavKind, PaletteCmd, Tracklet};
use crate::data::View;
use crate::i18n;
use crate::services::window_state::Favorite;
use gpui::{Context, Window};
use uuid::Uuid;
use web_time::Instant;

impl Tracklet {
    /// What the star in the nav bar applies to: the open issue, else the current project / view / cycle.
    pub fn favorite_target(&self) -> Option<(FavKind, Uuid)> {
        if let Some(d) = &self.detail {
            return Some((FavKind::Issue, d.id));
        }
        match &self.view {
            View::Project(p) => Some((FavKind::Project, *p)),
            View::Saved(v) => Some((FavKind::View, *v)),
            View::Cycle(c) => Some((FavKind::Cycle, *c)),
            _ => None,
        }
    }

    /// Star or unstar `(kind, id)` and say so.
    pub fn toggle_favorite(&mut self, kind: FavKind, id: Uuid, cx: &mut Context<Self>) {
        let on = self.nav.favorites.toggle(kind, id);
        self.nav.dirty = true;
        self.toasts.push((
            if on {
                i18n::t(i18n::MAC_SHELL_ADDED_TO_FAVORITES)
            } else {
                i18n::t(i18n::MAC_SHELL_REMOVED_FROM_FAVORITES)
            }
            .into(),
            Instant::now(),
        ));
        cx.notify();
    }

    /// Star or unstar what is showing; a toast explains when nothing can be starred here.
    pub fn toggle_favorite_current(&mut self, cx: &mut Context<Self>) {
        match self.favorite_target() {
            Some((k, id)) => self.toggle_favorite(k, id, cx),
            None => {
                self.toasts.push((
                    i18n::t(i18n::MAC_SHELL_OPEN_AN_ISSUE_PROJECT_OR_VIEW).into(),
                    Instant::now(),
                ));
                cx.notify();
            }
        }
    }

    /// Drag-reorder: put favourite `from` before position `to`.
    pub fn move_favorite(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.nav.favorites.move_to(from, to);
        self.nav.dirty = true;
        cx.notify();
    }

    /// Open a favourite from the sidebar.
    pub fn open_favorite(&mut self, f: &Favorite, window: &mut Window, cx: &mut Context<Self>) {
        match FavKind::parse(&f.kind) {
            Some(FavKind::Issue) => self.run_cmd(PaletteCmd::Open(f.id), window, cx),
            Some(FavKind::Project) => self.set_view(View::Project(f.id), window, cx),
            Some(FavKind::View) => self.set_view(View::Saved(f.id), window, cx),
            Some(FavKind::Cycle) => self.set_view(View::Cycle(f.id), window, cx),
            None => {}
        }
    }

    /// Open the context menu of a saved view or project at window position `at`.
    pub fn open_entity_menu(
        &mut self,
        target: EntityTarget,
        at: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        ui::claim_right_click();
        self.nav.entity_menu = Some(EntityMenu {
            target,
            x: at.0,
            y: at.1,
        });
        cx.notify();
    }

    /// Close the entity menu.
    pub fn close_entity_menu(&mut self, cx: &mut Context<Self>) {
        if self.nav.entity_menu.take().is_some() {
            cx.notify();
        }
    }

    /// Favourite kind and id of a menu target.
    pub fn entity_favorite(target: EntityTarget) -> (FavKind, Uuid) {
        match target {
            EntityTarget::View(id) => (FavKind::View, id),
            EntityTarget::Project(id) => (FavKind::Project, id),
        }
    }

    /// Delete a saved view from its menu; leave its page when it is showing.
    pub fn delete_view_from_menu(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let team = self.view_team(id);
        self.delete_saved_view(id, cx);
        if self.view == View::Saved(id) {
            let list = team.map_or(View::Views, View::TeamViews);
            self.set_view(list, window, cx);
        }
    }
}
