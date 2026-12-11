//! Opening, switching, closing and pinning tabs, and bringing the pinned ones back.
//!
//! Owns: `Tracklet::{new_tab, open_in_new_tab, select_tab, step_tab, close_tab,
//! toggle_tab_pin, pinned_tabs, restore_tabs}`.
//! Entry points: the tab strip, the keymap, the command menu and ⌘-click on a sidebar row.
//! Depends on: `app/state/tabs.rs`, `navigation` (`apply_route`).
//! Not allowed: rendering.
use crate::app::{Route, Tabs, Tracklet, parse_route_key, route_key};
use crate::data::View;
use crate::i18n;
use crate::services::window_state::SavedTab;
use gpui::{Context, Window};
use web_time::Instant;

impl Tracklet {
    /// A new tab showing what shows now.
    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.current_route();
        self.open_tab(here, window, cx);
    }

    /// A new tab on `view`.
    pub(crate) fn open_in_new_tab(
        &mut self,
        view: View,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_tab(Route { view, detail: None }, window, cx);
    }

    fn open_tab(&mut self, start: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_history();
        self.remember_view();
        if self.nav.tabs.open(&mut self.nav.history, start.clone()) {
            self.apply_route(start, window, cx);
        } else {
            let why = i18n::t(i18n::MAC_APP_CLOSE_ATAB_BEFORE_OPENING_ANOTHER);
            self.toasts.push((why.into(), Instant::now()));
            cx.notify();
        }
    }

    /// Show the tab at `i`.
    pub(crate) fn select_tab(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_history();
        self.remember_view();
        if self.nav.tabs.select(&mut self.nav.history, i) {
            let r = self.nav.history.current().clone();
            self.apply_route(r, window, cx);
        }
    }

    /// The next (`1`) or previous (`-1`) tab, around the ends.
    pub(crate) fn step_tab(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.nav.tabs.list().len() as isize;
        let to = (self.nav.tabs.active() as isize + by).rem_euclid(n);
        self.select_tab(to as usize, window, cx);
    }

    /// Close the tab at `i` (`None`: the one showing).
    pub(crate) fn close_tab(
        &mut self,
        i: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_history();
        self.remember_view();
        let i = i.unwrap_or_else(|| self.nav.tabs.active());
        if self.nav.tabs.close(&mut self.nav.history, i) {
            let r = self.nav.history.current().clone();
            self.apply_route(r, window, cx);
        }
        self.nav.dirty = true;
        cx.notify();
    }

    pub(crate) fn toggle_tab_pin(&mut self, i: Option<usize>, cx: &mut Context<Self>) {
        self.sync_history();
        let i = i.unwrap_or_else(|| self.nav.tabs.active());
        self.nav.tabs.toggle_pin(i);
        self.nav.dirty = true;
        cx.notify();
    }

    /// The pinned tabs as the state file keeps them.
    pub(crate) fn pinned_tabs(&self) -> Vec<SavedTab> {
        let tabs = &self.nav.tabs;
        tabs.list()
            .iter()
            .enumerate()
            .filter(|(_, t)| t.pinned)
            .map(|(i, _)| {
                // The tab showing may be ahead of its history until the next frame.
                let r = if i == tabs.active() {
                    self.current_route()
                } else {
                    tabs.route(i, &self.nav.history).clone()
                };
                SavedTab {
                    route: route_key(&r.view),
                    detail: r.detail,
                }
            })
            .collect()
    }

    /// Bring the pinned tabs back; those pointing at something gone are left out.
    pub(crate) fn restore_tabs(&mut self, saved: &[SavedTab]) {
        let pinned: Vec<Route> = saved
            .iter()
            .filter_map(|t| {
                let view = parse_route_key(&t.route).filter(|v| self.route_exists(v))?;
                Some(Route {
                    view,
                    detail: t.detail,
                })
            })
            .collect();
        self.nav.tabs = Tabs::restore(&mut self.nav.history, pinned);
    }
}
