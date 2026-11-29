//! The tabs of the window, each with its own back / forward history. The history of the tab
//! showing lives in `NavState::history`; the others wait here. Pinned tabs stand first, are not
//! closed by accident, and come back after a restart.
//!
//! Owns: `Tabs`, `Tab`.
//! Entry points: `Tabs::{open, select, close, toggle_pin, restore}`.
//! Not allowed: gpui or rendering.
use super::nav::{History, Route};

/// Most tabs open at once.
pub const MAX_TABS: usize = 20;

#[derive(Clone, Debug)]
pub struct Tab {
    /// Stable while the tab lives (element ids).
    pub id: u64,
    pub pinned: bool,
    /// `None` while the tab is showing.
    history: Option<History>,
}

#[derive(Clone, Debug)]
pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
    next: u64,
}

impl Default for Tabs {
    fn default() -> Self {
        Tabs {
            list: vec![Tab {
                id: 0,
                pinned: false,
                history: None,
            }],
            active: 0,
            next: 1,
        }
    }
}

impl Tabs {
    pub fn list(&self) -> &[Tab] {
        &self.list
    }

    pub fn active(&self) -> usize {
        self.active
    }

    /// Whether there is anything a tab strip would tell: several tabs, or a pinned one.
    pub fn shown(&self) -> bool {
        self.list.len() > 1 || self.list.iter().any(|t| t.pinned)
    }

    /// Where the tab at `i` is. `showing`: the history of the active tab.
    pub fn route<'a>(&'a self, i: usize, showing: &'a History) -> &'a Route {
        let parked = self.list.get(i).and_then(|t| t.history.as_ref());
        parked.unwrap_or(showing).current()
    }

    /// Open a tab at `start` after the active one and show it. False when there are too many.
    pub fn open(&mut self, showing: &mut History, start: Route) -> bool {
        if self.list.len() >= MAX_TABS {
            return false;
        }
        let old = std::mem::replace(showing, History::new(start));
        self.list[self.active].history = Some(old);
        // New tabs stand after the pinned ones.
        let pinned = self.list.iter().filter(|t| t.pinned).count();
        self.active = (self.active + 1).max(pinned);
        let tab = Tab {
            id: self.next,
            pinned: false,
            history: None,
        };
        self.next += 1;
        self.list.insert(self.active, tab);
        true
    }

    /// Show the tab at `i`; false when it already shows or is not there.
    pub fn select(&mut self, showing: &mut History, i: usize) -> bool {
        if i == self.active {
            return false;
        }
        let Some(coming) = self.list.get_mut(i).and_then(|t| t.history.take()) else {
            return false;
        };
        let leaving = std::mem::replace(showing, coming);
        self.list[self.active].history = Some(leaving);
        self.active = i;
        true
    }

    /// Close the tab at `i`. A pinned tab and the last one stay. True when what shows changed.
    pub fn close(&mut self, showing: &mut History, i: usize) -> bool {
        if self.list.len() < 2 || self.list.get(i).is_none_or(|t| t.pinned) {
            return false;
        }
        let was_showing = i == self.active;
        if was_showing {
            // The neighbour takes over: the one after, else the one before.
            let to = if i + 1 < self.list.len() {
                i + 1
            } else {
                i - 1
            };
            self.select(showing, to);
        }
        self.list.remove(i);
        if self.active > i {
            self.active -= 1;
        }
        was_showing
    }

    /// Pin the tab at `i` to the end of the pinned ones, or unpin it to just after them.
    pub fn toggle_pin(&mut self, i: usize) {
        let Some(pinned) = self.list.get(i).map(|t| t.pinned) else {
            return;
        };
        let showing = self.list[self.active].id;
        let mut tab = self.list.remove(i);
        tab.pinned = !pinned;
        let at = self.list.iter().filter(|t| t.pinned).count();
        self.list.insert(at, tab);
        self.active = self.list.iter().position(|t| t.id == showing).unwrap_or(0);
    }

    /// The tabs of a restart: the `pinned` routes, then the route `showing` is on unless one of
    /// them already is there, in which case that one shows.
    pub fn restore(showing: &mut History, pinned: Vec<Route>) -> Tabs {
        if pinned.is_empty() {
            return Tabs::default();
        }
        let here = showing.current().clone();
        let at = pinned.iter().position(|r| *r == here);
        let mut list: Vec<Tab> = pinned
            .into_iter()
            .take(MAX_TABS - 1)
            .enumerate()
            .map(|(i, r)| Tab {
                id: i as u64,
                pinned: true,
                history: (Some(i) != at).then(|| History::new(r)),
            })
            .collect();
        let active = at.filter(|i| *i < list.len()).unwrap_or_else(|| {
            list.push(Tab {
                id: list.len() as u64,
                pinned: false,
                history: None,
            });
            list.len() - 1
        });
        let next = list.len() as u64;
        Tabs { list, active, next }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::View;

    fn at(view: View) -> Route {
        Route { view, detail: None }
    }

    fn views(t: &Tabs, h: &History) -> Vec<View> {
        (0..t.list().len())
            .map(|i| t.route(i, h).view.clone())
            .collect()
    }

    #[test]
    fn each_tab_keeps_its_own_history() {
        let mut h = History::new(at(View::Inbox));
        let mut t = Tabs::default();
        assert!(!t.shown());
        assert!(t.open(&mut h, at(View::Projects)));
        h.push(at(View::Cycles));
        assert_eq!(views(&t, &h), [View::Inbox, View::Cycles]);
        assert!(t.select(&mut h, 0));
        assert!(!h.can_back(), "the first tab saw one place");
        assert!(t.select(&mut h, 1));
        assert_eq!(h.back().map(|r| r.view), Some(View::Projects));
    }

    #[test]
    fn closing_shows_a_neighbour_and_spares_pinned_and_last_tabs() {
        let mut h = History::new(at(View::Inbox));
        let mut t = Tabs::default();
        assert!(!t.close(&mut h, 0), "the last tab stays");
        t.open(&mut h, at(View::Projects));
        t.open(&mut h, at(View::Cycles));
        t.toggle_pin(2);
        assert_eq!(views(&t, &h), [View::Cycles, View::Inbox, View::Projects]);
        assert_eq!(t.active(), 0, "the shown tab stays shown as it moves");
        assert!(!t.close(&mut h, 0), "pinned");
        assert!(t.select(&mut h, 2));
        assert!(t.close(&mut h, 2), "the one before takes over");
        assert_eq!(h.current().view, View::Inbox);
        assert!(!t.close(&mut h, 5));
        t.toggle_pin(0);
        assert!(!t.list()[0].pinned);
    }

    #[test]
    fn a_restart_brings_back_the_pinned_tabs() {
        let mut h = History::new(at(View::Inbox));
        assert!(!Tabs::restore(&mut h, vec![]).shown());
        let t = Tabs::restore(&mut h, vec![at(View::Projects), at(View::Cycles)]);
        assert_eq!(views(&t, &h), [View::Projects, View::Cycles, View::Inbox]);
        assert_eq!(t.active(), 2);
        let mut h = History::new(at(View::Cycles));
        let t = Tabs::restore(&mut h, vec![at(View::Projects), at(View::Cycles)]);
        assert_eq!((t.list().len(), t.active()), (2, 1));
    }
}
