//! Page transitions: how the main pane arrives when what it shows changes (destination, back /
//! forward, issue opened or closed, previous / next issue, list <-> board, header tabs).
//!
//! Owns: `PageMotion` (pure, unit-tested: remembers the trail of routes to tell back from
//! forward), `Tracklet::observe_page`, `page_swap`, `list_swap`.
//! Entry points: `root_view::render` (observe once per frame, then wrap the pane with one swap).
//! Depends on: `app::Route`, `ui::motion::swap`. Not allowed: changing navigation state.
use super::*;
use ui::motion::Enter;

/// Most routes remembered to recognise back / forward.
const TRAIL: usize = 32;

/// The part of a page below its route: header tab or display mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum PageTab {
    #[default]
    None,
    /// All / Active / Backlog of an issue list.
    Preset(u8),
    /// Tab of My issues.
    Mine(u8),
    /// List / timeline of the projects page.
    Projects(bool),
    /// Status tab of the initiatives list.
    Initiatives(u8),
}

/// What the page showed last frame and how its latest change arrives.
#[derive(Clone, Debug, Default)]
pub struct PageMotion {
    trail: Vec<Route>,
    pos: usize,
    tab: PageTab,
    enter: Option<Enter>,
}

/// Team of a list or board route, and whether it is the board.
fn team_layout(v: &View) -> Option<(Uuid, bool)> {
    match v {
        View::Team(t) => Some((*t, false)),
        View::Board(t) => Some((*t, true)),
        _ => None,
    }
}

/// How `next` arrives after `prev` when it was not reached through history.
fn push_enter(prev: &Route, next: &Route) -> Enter {
    let same_view = prev.view == next.view;
    match (prev.detail, next.detail) {
        // Opening an issue drills in; closing it comes back out.
        (None, Some(_)) => Enter::from_right(),
        (Some(_), None) if same_view => Enter::from_left(),
        // Previous / next issue: the frame stays, the content cross-fades.
        (Some(_), Some(_)) if same_view => Enter::fade(),
        _ => match (team_layout(&prev.view), team_layout(&next.view)) {
            (Some((a, false)), Some((b, true))) if a == b => Enter::from_right(),
            (Some((a, true)), Some((b, false))) if a == b => Enter::from_left(),
            _ => Enter::rise(),
        },
    }
}

impl PageMotion {
    /// Record what shows now. `can_forward` is the history's, which tells a step back from a
    /// visit to the same place. Returns how the latest change arrives.
    pub fn observe(&mut self, route: &Route, can_forward: bool, tab: PageTab) -> Enter {
        match self.trail.get(self.pos) {
            None => {
                self.trail.push(route.clone());
                self.tab = tab;
            }
            Some(prev) if prev != route => {
                let back = can_forward && self.pos > 0 && self.trail[self.pos - 1] == *route;
                let forward = !back && self.trail.get(self.pos + 1) == Some(route);
                let enter = if back {
                    self.pos -= 1;
                    Enter::from_left()
                } else if forward {
                    self.pos += 1;
                    Enter::from_right()
                } else {
                    let enter = push_enter(prev, route);
                    self.trail.truncate(self.pos + 1);
                    self.trail.push(route.clone());
                    if self.trail.len() > TRAIL {
                        self.trail.remove(0);
                    }
                    self.pos = self.trail.len() - 1;
                    enter
                };
                self.enter = Some(enter);
                self.tab = tab;
            }
            Some(_) if self.tab != tab => {
                self.tab = tab;
                // Under a list header only the rows move; elsewhere the tabs fade with the page.
                self.enter = Some(match tab {
                    PageTab::Preset(_) => Enter::rise(),
                    _ => Enter::soft(),
                });
            }
            Some(_) => {}
        }
        self.enter.unwrap_or(Enter::rise())
    }

    /// Value that changes exactly when the page should arrive again.
    fn key(&self) -> u64 {
        let route = self
            .trail
            .get(self.pos)
            .map(|r| (route_key(&r.view), r.detail));
        ui::motion::key_of((route, self.tab))
    }

    /// The tab of the previous frame (kept while a custom filter matches no preset).
    fn tab(&self) -> PageTab {
        self.tab
    }
}

impl Tracklet {
    fn page_tab(&self) -> PageTab {
        match self.view {
            View::Team(_) | View::Board(_) => {
                if self.filter.is_empty() {
                    PageTab::Preset(0)
                } else if self.filter.only_kinds(&[1, 2]) {
                    PageTab::Preset(1)
                } else if self.filter.only_kinds(&[0]) {
                    PageTab::Preset(2)
                } else {
                    self.page_motion.tab()
                }
            }
            View::MyIssues => PageTab::Mine(self.my_ui.tab as u8),
            View::Initiatives => PageTab::Initiatives(self.init_ui.tab as u8),
            View::Projects | View::TeamProjects(_) => {
                PageTab::Projects(self.proj.mode == crate::screens::projects::ProjMode::Timeline)
            }
            _ => PageTab::None,
        }
    }

    /// Once per frame, before the panes are built.
    pub(crate) fn observe_page(&mut self) {
        let tab = self.page_tab();
        let route = self.current_route();
        let forward = self.nav.history.can_forward();
        self.page_motion.observe(&route, forward, tab);
    }

    fn arrive(&self, pane: gpui::Div, content: AnyElement) -> AnyElement {
        let enter = self.page_motion.enter.unwrap_or(Enter::rise());
        ui::motion::swap("page", self.page_motion.key(), enter, pane.child(content))
            .into_any_element()
    }

    /// A whole pane (nav bar excluded) arriving.
    pub(crate) fn page_swap(&self, content: AnyElement) -> AnyElement {
        self.arrive(div().flex_1().min_w_0().h_full().flex(), content)
    }

    /// The body under a list header arriving (the header stays put).
    pub(crate) fn list_swap(&self, content: AnyElement) -> AnyElement {
        self.arrive(div().flex_1().min_h_0().w_full().flex().flex_col(), content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(view: View, detail: Option<u128>) -> Route {
        Route {
            view,
            detail: detail.map(Uuid::from_u128),
        }
    }

    fn team(n: u128) -> View {
        View::Team(Uuid::from_u128(n))
    }

    #[test]
    fn sidebar_destinations_rise_and_history_has_direction() {
        let mut m = PageMotion::default();
        let (a, b) = (at(View::Inbox, None), at(View::MyIssues, None));
        m.observe(&a, false, PageTab::None);
        assert_eq!(m.observe(&b, false, PageTab::None), Enter::rise());
        assert_eq!(m.observe(&a, true, PageTab::None), Enter::from_left());
        assert_eq!(m.observe(&b, false, PageTab::None), Enter::from_right());
    }

    #[test]
    fn clicking_back_to_the_previous_place_is_not_a_step_back() {
        let mut m = PageMotion::default();
        let (a, b) = (at(View::Inbox, None), at(View::MyIssues, None));
        m.observe(&a, false, PageTab::None);
        m.observe(&b, false, PageTab::None);
        assert_eq!(m.observe(&a, false, PageTab::None), Enter::rise());
    }

    #[test]
    fn issues_open_from_the_right_and_close_to_the_left() {
        let mut m = PageMotion::default();
        m.observe(&at(team(1), None), false, PageTab::Preset(0));
        let open = m.observe(&at(team(1), Some(7)), false, PageTab::Preset(0));
        assert_eq!(open, Enter::from_right());
        let next = m.observe(&at(team(1), Some(8)), false, PageTab::Preset(0));
        assert_eq!(next, Enter::fade());
        let close = m.observe(&at(team(1), None), false, PageTab::Preset(0));
        assert_eq!(close, Enter::from_left());
    }

    #[test]
    fn board_and_list_of_a_team_switch_sideways() {
        let mut m = PageMotion::default();
        let board = at(View::Board(Uuid::from_u128(1)), None);
        m.observe(&at(team(1), None), false, PageTab::None);
        assert_eq!(m.observe(&board, false, PageTab::None), Enter::from_right());
        assert_eq!(
            m.observe(&at(team(1), None), false, PageTab::None),
            Enter::from_left()
        );
        assert_eq!(
            m.observe(&at(team(2), None), false, PageTab::None),
            Enter::rise()
        );
    }

    #[test]
    fn a_tab_change_changes_the_key_and_staying_does_not() {
        let mut m = PageMotion::default();
        let r = at(team(1), None);
        m.observe(&r, false, PageTab::Preset(0));
        let k = m.key();
        m.observe(&r, false, PageTab::Preset(0));
        assert_eq!(m.key(), k);
        m.observe(&r, false, PageTab::Preset(1));
        assert_ne!(m.key(), k);
    }
}
